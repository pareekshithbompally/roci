//! A model's structured output, defined once: the JSON schema the model is given comes from it, and its reply is read
//! against it leniently — whatever fits is kept, so one malformed field never costs the rest.

use serde_json::{Map, Value, json};

/// What one field holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Kind {
    /// Text, trimmed; `min_one`: not empty once trimmed.
    Text { min_one: bool },
    /// One of these words.
    Choice(Vec<String>),
    /// A list of one kind of field.
    List(Box<Field>),
    /// An object with exactly these properties, in order.
    Object(Vec<(String, Field)>),
}

/// One field: what it holds, its description (prompt text: it is what the model reads), and whether it may be left
/// out.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Field {
    pub kind: Kind,
    pub description: Option<String>,
    pub optional: bool,
}

impl Field {
    /// Trimmed text.
    pub fn text() -> Field {
        Field::of(Kind::Text { min_one: false })
    }

    /// Trimmed text that isn't empty.
    pub fn line() -> Field {
        Field::of(Kind::Text { min_one: true })
    }

    pub fn choice(words: &[impl AsRef<str>]) -> Field {
        Field::of(Kind::Choice(words.iter().map(|w| w.as_ref().to_string()).collect()))
    }

    pub fn list(item: Field) -> Field {
        Field::of(Kind::List(Box::new(item)))
    }

    pub fn object(properties: Vec<(&str, Field)>) -> Field {
        Field::of(Kind::Object(
            properties
                .into_iter()
                .map(|(name, field)| (name.to_string(), field))
                .collect(),
        ))
    }

    fn of(kind: Kind) -> Field {
        Field {
            kind,
            description: None,
            optional: false,
        }
    }

    pub fn describe(mut self, description: &str) -> Field {
        self.description = Some(description.to_string());
        self
    }

    pub fn optional(mut self) -> Field {
        self.optional = true;
        self
    }

    /// The object's properties with `more` added after them. As zod's `.extend()` did, the result carries no
    /// description (the analysis schema with the user's notes has none on its summary).
    pub fn extend(mut self, more: Vec<(&str, Field)>) -> Field {
        self.description = None;
        if let Kind::Object(properties) = &mut self.kind {
            properties.extend(more.into_iter().map(|(name, field)| (name.to_string(), field)));
        }
        self
    }
}

/// The field's JSON schema without its optionality (draft 7, as zod writes it: the shape's keys, then the
/// description).
fn write_node(field: &Field) -> Map<String, Value> {
    let mut node = Map::new();
    match &field.kind {
        Kind::Text { min_one } => {
            node.insert("type".into(), json!("string"));
            if *min_one {
                node.insert("minLength".into(), json!(1));
            }
        }
        Kind::Choice(words) => {
            node.insert("type".into(), json!("string"));
            node.insert("enum".into(), json!(words));
        }
        Kind::List(item) => {
            node.insert("type".into(), json!("array"));
            node.insert("items".into(), write_strict(item));
        }
        Kind::Object(properties) => {
            node.insert("type".into(), json!("object"));
            let written: Map<String, Value> = properties
                .iter()
                .map(|(name, field)| (name.clone(), write_strict(field)))
                .collect();
            node.insert("properties".into(), Value::Object(written));
            node.insert(
                "required".into(),
                json!(properties.iter().map(|(name, _)| name).collect::<Vec<_>>()),
            );
            node.insert("additionalProperties".into(), json!(false));
        }
    }
    if let Some(description) = &field.description {
        node.insert("description".into(), json!(description));
    }
    node
}

/// The field in strict form: required, and an optional one is either its value or null, with its description outside.
fn write_strict(field: &Field) -> Value {
    let mut node = write_node(field);
    if !field.optional {
        return Value::Object(node);
    }
    let description = node.remove("description");
    let mut nullable = Map::new();
    if let Some(description) = description {
        nullable.insert("description".into(), description);
    }
    nullable.insert("anyOf".into(), json!([Value::Object(node), { "type": "null" }]));
    Value::Object(nullable)
}

/// The JSON schema a model is given, in strict form (OpenAI's strict structured output rejects a schema with an
/// optional property; every provider accepts the strict form): every object lists all its properties as required (an
/// optional one may be null), descriptions kept, no `$schema` key (some on-device models reject it). A null sent back
/// for an optional field is read as absent (`read_reply`).
pub fn make_json_schema(field: &Field) -> Value {
    write_strict(field)
}

/// `value` when it fits `field` exactly (text trimmed), else None.
fn parse_exact(field: &Field, value: &Value) -> Option<Value> {
    match (&field.kind, value) {
        (Kind::Text { min_one }, Value::String(text)) => {
            let trimmed = text.trim();
            (!*min_one || !trimmed.is_empty()).then(|| json!(trimmed))
        }
        (Kind::Choice(words), Value::String(word)) => words.contains(word).then(|| value.clone()),
        (Kind::List(item), Value::Array(items)) => items
            .iter()
            .map(|i| parse_exact(item, i))
            .collect::<Option<Vec<_>>>()
            .map(Value::Array),
        (Kind::Object(properties), Value::Object(record)) => {
            // A strict object: no key it doesn't name.
            if record.keys().any(|key| !properties.iter().any(|(name, _)| name == key)) {
                return None;
            }
            let mut read = Map::new();
            for (name, field) in properties {
                match record.get(name) {
                    None if field.optional => {}
                    None => return None,
                    Some(value) => {
                        read.insert(name.clone(), parse_exact(field, value)?);
                    }
                }
            }
            Some(Value::Object(read))
        }
        _ => None,
    }
}

/// One field: as given when it fits; a list keeps its items that fit; a nested object is read the same way; anything
/// else takes its empty value (`""`, `[]`), or stays out (None) when optional (null included) or a choice.
fn read_field(field: &Field, value: Option<&Value>) -> Option<Value> {
    // The strict schema sends an optional field as required-or-null: null means it was left out.
    if field.optional && matches!(value, None | Some(Value::Null)) {
        return None;
    }
    if let Some(exact) = value.and_then(|v| parse_exact(field, v)) {
        return Some(exact);
    }
    match &field.kind {
        Kind::Object(_) => Some(read_object(field, value)),
        Kind::List(item) => {
            let Some(Value::Array(items)) = value else {
                return (!field.optional).then(|| json!([]));
            };
            let kept = items
                .iter()
                .filter_map(|i| match item.kind {
                    Kind::Object(_) => parse_exact(item, &read_object(item, Some(i))),
                    _ => parse_exact(item, i),
                })
                .collect();
            Some(Value::Array(kept))
        }
        _ if field.optional => None,
        Kind::Text { .. } => Some(json!("")),
        Kind::Choice(_) => None,
    }
}

fn read_object(field: &Field, raw: Option<&Value>) -> Value {
    let Kind::Object(properties) = &field.kind else {
        return Value::Null;
    };
    let empty = Map::new();
    let record = raw.and_then(Value::as_object).unwrap_or(&empty);
    let read: Map<String, Value> = properties
        .iter()
        .filter_map(|(name, field)| read_field(field, record.get(name)).map(|value| (name.clone(), value)))
        .collect();
    Value::Object(read)
}

/// `raw` read against the object `schema`; never fails. Text and lists are always present (empty when missing).
pub fn read_reply(schema: &Field, raw: &Value) -> Value {
    read_object(schema, Some(raw))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn schema() -> Field {
        Field::object(vec![
            ("title", Field::text().describe("A title.")),
            (
                "items",
                Field::list(Field::object(vec![
                    ("text", Field::line()),
                    ("owner", Field::line().optional().describe("Who.")),
                ])),
            ),
            ("kind", Field::choice(&["a", "b"])),
        ])
    }

    #[test]
    fn optional_fields_are_required_or_null_with_their_description_outside() {
        let json = make_json_schema(&schema());
        assert_eq!(json["required"], json!(["title", "items", "kind"]));
        assert_eq!(
            json["properties"]["items"]["items"]["properties"]["owner"],
            json!({ "description": "Who.", "anyOf": [{ "type": "string", "minLength": 1 }, { "type": "null" }] })
        );
        assert_eq!(
            json["properties"]["items"]["items"]["required"],
            json!(["text", "owner"])
        );
    }

    #[test]
    fn a_reply_keeps_what_fits() {
        let read = read_reply(
            &schema(),
            &json!({
                "title": "  Budget  ",
                "items": [{ "text": "Send", "owner": null }, { "text": "" }, { "text": "Call", "owner": "Ana", "extra": 1 }, 3],
                "kind": "c",
            }),
        );
        assert_eq!(
            read,
            json!({ "title": "Budget", "items": [{ "text": "Send" }, { "text": "Call", "owner": "Ana" }] })
        );
    }

    #[test]
    fn a_missing_or_wrong_field_takes_its_empty_value() {
        assert_eq!(read_reply(&schema(), &json!(null)), json!({ "title": "", "items": [] }));
        assert_eq!(
            read_reply(&schema(), &json!({ "title": 7, "items": "x" })),
            json!({ "title": "", "items": [] })
        );
    }
}
