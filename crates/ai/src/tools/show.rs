//! show: the model draws a chart, a few headline figures or a table in the chat, in the app's own design. It only presents
//! figures an earlier tool returned; the view goes to the chat, and the model reads one line saying what was shown.
//!
//! What the model sends is one flat object (so every provider's tool calling reads it); its fields are checked per kind
//! here, so a malformed call comes back as an error the model can fix.

use futures::future::BoxFuture;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::{AgentTool, Args, ToolContext, ToolResult, ToolResultMeta, ok};
use crate::Result;

pub const SHOW_TOOL: &str = "show";

const KINDS: [&str; 3] = ["chart", "stats", "table"];
const CHART_TYPES: [&str; 3] = ["line", "area", "bar"];

/// How much one view may hold: one series per colour slot, a year of days, a few figures, a readable table.
const MAX_SERIES: usize = 8;
const MAX_POINTS: usize = 366;
const MAX_STATS: usize = 4;
const MAX_COLUMNS: usize = 8;
const MAX_ROWS: usize = 200;

const DESCRIPTION: &str = "Show charts, headline figures or tables in the chat (a chart, graph or plot; key figures; a table), drawn in the app’s own design, when numbers read better seen than written: a trend, a comparison, key figures, rows of data. Only figures an earlier tool returned in this conversation, with where they came from in `source`; never invent, estimate or fill in numbers. It appears on its own, so don’t repeat its figures.";

/// Where a view's figures came from.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct ViewSource {
    pub name: String,
    pub url: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct Series {
    pub name: String,
    pub values: Vec<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct Stat {
    pub label: String,
    pub value: String,
    pub change: Option<String>,
}

/// A view the chat draws natively, after the call that made it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ResultView {
    Chart {
        title: String,
        source: ViewSource,
        chart_type: String,
        labels: Vec<String>,
        series: Vec<Series>,
        unit: Option<String>,
    },
    Stats {
        title: String,
        source: ViewSource,
        stats: Vec<Stat>,
        as_of: Option<String>,
    },
    Table {
        title: String,
        source: ViewSource,
        columns: Vec<String>,
        rows: Vec<Vec<String>>,
    },
}

/// The line the model reads back: what is on screen now, so it doesn't repeat the figures.
fn shown_line(view: &ResultView) -> String {
    let (what, title, source) = match view {
        ResultView::Chart {
            chart_type,
            title,
            source,
            ..
        } => (format!("a {chart_type} chart"), title, source),
        ResultView::Stats {
            stats, title, source, ..
        } => (format!("{} figure(s)", stats.len()), title, source),
        ResultView::Table {
            rows, title, source, ..
        } => (format!("a table of {} row(s)", rows.len()), title, source),
    };
    format!(
        "Shown to the user: {what}, \"{title}\" (source: {}). Don't repeat its figures; add at most one short line.",
        source.name
    )
}

/// A figure the model may send as a number or as text, as text.
fn figure_text(value: &Value) -> Option<String> {
    match value {
        Value::String(s) => Some(s.clone()),
        Value::Number(n) => Some(n.to_string()),
        _ => None,
    }
}

/// An http or https address.
fn is_web_url(url: &str) -> bool {
    ["http://", "https://"].iter().any(|scheme| {
        url.strip_prefix(scheme)
            .is_some_and(|rest| !rest.is_empty() && !rest.starts_with('/'))
    })
}

/// An array field, at most `max` long, each item read by `read`.
fn read_array<T>(
    args: &mut Args,
    field: &str,
    max: usize,
    mut read: impl FnMut(&Value) -> std::result::Result<T, String>,
) -> Option<Vec<T>> {
    let value = args.get_value(field).cloned()?;
    let Some(items) = value.as_array() else {
        args.add_problem(field, "Invalid input: expected array");
        return None;
    };
    if items.len() > max {
        args.add_problem(field, format!("Too big: expected array to have <={max} items"));
        return None;
    }
    let mut out = Vec::with_capacity(items.len());
    for (i, item) in items.iter().enumerate() {
        match read(item) {
            Ok(v) => out.push(v),
            Err(problem) => {
                args.add_problem(&format!("{field}.{i}"), problem);
                return None;
            }
        }
    }
    Some(out)
}

fn words(value: Option<&Value>, what: &str) -> std::result::Result<String, String> {
    match value.and_then(Value::as_str).map(str::trim) {
        Some(s) if !s.is_empty() => Ok(s.to_owned()),
        _ => Err(format!("{what}: expected text")),
    }
}

/// What a kind needs that the call left out or got wrong, in words the model can act on.
fn list_problems(
    kind: &str,
    chart_type: &str,
    labels: &[String],
    series: &[Series],
    stats: &[Stat],
    columns: &[String],
    rows: &[Vec<String>],
) -> Vec<String> {
    match kind {
        "chart" => {
            let count = labels.len();
            if count == 0 || series.is_empty() {
                return vec!["A chart needs `labels` and at least one entry in `series`.".into()];
            }
            if count < 2 && chart_type != "bar" {
                return vec!["A line or area chart needs at least 2 labels; use `chart_type: \"bar\"` for one.".into()];
            }
            series
                .iter()
                .filter(|s| s.values.len() != count)
                .map(|s| {
                    format!(
                        "Series \"{}\" has {} values for {count} labels.",
                        s.name,
                        s.values.len()
                    )
                })
                .collect()
        }
        "stats" if stats.is_empty() => vec!["Stats need at least one entry in `stats`.".into()],
        "stats" => Vec::new(),
        _ => {
            let width = columns.len();
            if width == 0 || rows.is_empty() {
                return vec!["A table needs `columns` and at least one row in `rows`.".into()];
            }
            rows.iter()
                .enumerate()
                .filter(|(_, row)| row.len() != width)
                .map(|(i, row)| format!("Row {} has {} cells for {width} columns.", i + 1, row.len()))
                .collect()
        }
    }
}

/// A checked call as the view it draws, or the error the model reads.
pub fn build_result_view(args: Value) -> std::result::Result<ResultView, Box<ToolResult>> {
    let mut args = Args::new(args);
    let kind = args.require_choice("kind", &KINDS);
    let title = args.read_text("title", true);
    let source = args.read_text("source", true);
    let source_url = args.read_text("source_url", false);
    if let Some(url) = &source_url
        && !is_web_url(url)
    {
        args.add_problem("source_url", "Invalid URL");
    }
    let chart_type = args
        .read_choice("chart_type", &CHART_TYPES, Some("line"))
        .unwrap_or("line");
    let labels = read_array(&mut args, "labels", MAX_POINTS, |v| {
        v.as_str()
            .map(|s| s.trim().to_owned())
            .ok_or_else(|| "Invalid input: expected string".into())
    });
    let series = read_array(&mut args, "series", MAX_SERIES, |v| {
        let name = words(v.get("name"), "name")?;
        let values = v
            .get("values")
            .and_then(Value::as_array)
            .and_then(|vs| vs.iter().map(Value::as_f64).collect::<Option<Vec<f64>>>())
            .ok_or("values: expected numbers")?;
        Ok(Series { name, values })
    });
    let unit = args.read_text("unit", false);
    let stats = read_array(&mut args, "stats", MAX_STATS, |v| {
        let label = words(v.get("label"), "label")?;
        let value = v
            .get("value")
            .and_then(figure_text)
            .map(|s| s.trim().to_owned())
            .filter(|s| !s.is_empty())
            .ok_or("value: expected text or a number")?;
        let change = v.get("change").and_then(Value::as_str).map(|s| s.trim().to_owned());
        Ok(Stat { label, value, change })
    });
    let as_of = args.read_text("as_of", false);
    let columns = read_array(&mut args, "columns", MAX_COLUMNS, |v| {
        v.as_str()
            .map(|s| s.trim().to_owned())
            .ok_or_else(|| "Invalid input: expected string".into())
    });
    let rows = read_array(&mut args, "rows", MAX_ROWS, |v| {
        v.as_array()
            .and_then(|cells| cells.iter().map(figure_text).collect::<Option<Vec<String>>>())
            .ok_or_else(|| "Invalid input: expected a row of text or numbers".into())
    });
    if !args.has_problems() {
        let problems = list_problems(
            kind.unwrap_or_default(),
            chart_type,
            labels.as_deref().unwrap_or_default(),
            series.as_deref().unwrap_or_default(),
            stats.as_deref().unwrap_or_default(),
            columns.as_deref().unwrap_or_default(),
            rows.as_deref().unwrap_or_default(),
        );
        for problem in problems {
            args.add_problem("", problem);
        }
    }
    if let Some(bad) = args.finish_args(SHOW_TOOL) {
        return Err(Box::new(bad));
    }
    let source = ViewSource {
        name: source.unwrap_or_default(),
        url: source_url,
    };
    let title = title.unwrap_or_default();
    Ok(match kind.unwrap_or_default() {
        "chart" => ResultView::Chart {
            title,
            source,
            chart_type: chart_type.to_owned(),
            labels: labels.unwrap_or_default(),
            series: series.unwrap_or_default(),
            unit,
        },
        "stats" => ResultView::Stats {
            title,
            source,
            stats: stats.unwrap_or_default(),
            as_of,
        },
        _ => ResultView::Table {
            title,
            source,
            columns: columns.unwrap_or_default(),
            rows: rows.unwrap_or_default(),
        },
    })
}

pub struct ShowTool;

impl AgentTool for ShowTool {
    fn name(&self) -> &str {
        SHOW_TOOL
    }

    fn description(&self) -> String {
        DESCRIPTION.into()
    }

    fn parameters(&self) -> Value {
        let words = |description: &str| json!({ "type": "string", "minLength": 1, "description": description });
        json!({
            "type": "object",
            "properties": {
                "kind": { "type": "string", "enum": KINDS, "description": "chart: values over time or across categories. stats: one to a few headline figures. table: rows and columns." },
                "title": words("A short title naming what is shown."),
                "source": words("Where the figures came from: the website, app or meeting they were found in."),
                "source_url": { "type": "string", "format": "uri", "description": "The web page (http or https) the figures came from, when there is one." },
                "chart_type": { "type": "string", "enum": CHART_TYPES, "default": "line", "description": "chart: line for a trend, area for a trend of one total, bar to compare categories." },
                "labels": { "type": "array", "items": { "type": "string" }, "maxItems": MAX_POINTS, "description": "chart: the x-axis labels (dates or categories), in order." },
                "series": {
                    "type": "array",
                    "maxItems": MAX_SERIES,
                    "items": {
                        "type": "object",
                        "properties": {
                            "name": words("What this line or set of bars stands for, e.g. \"NVDA\"."),
                            "values": { "type": "array", "items": { "type": "number" }, "description": "One number per label, in the same order." }
                        },
                        "required": ["name", "values"]
                    },
                    "description": "chart: one or more series, each with a value per label."
                },
                "unit": { "type": "string", "description": "chart: the unit of the values, e.g. \"%\", \"USD\"." },
                "stats": {
                    "type": "array",
                    "maxItems": MAX_STATS,
                    "items": {
                        "type": "object",
                        "properties": {
                            "label": words("What the figure is, e.g. \"NVDA YTD\"."),
                            "value": { "anyOf": [{ "type": "string", "minLength": 1 }, { "type": "number" }], "description": "The figure as it should read, with its unit, e.g. \"-32.5%\" or \"$125.53\"." },
                            "change": { "type": "string", "description": "Its change, signed, e.g. \"+1.2% today\"." }
                        },
                        "required": ["label", "value"]
                    },
                    "description": "stats: the figures, side by side."
                },
                "as_of": { "type": "string", "description": "stats: when the figures were true, e.g. \"Nov 20, 2026\"." },
                "columns": { "type": "array", "items": { "type": "string" }, "maxItems": MAX_COLUMNS, "description": "table: the column headers." },
                "rows": {
                    "type": "array",
                    "maxItems": MAX_ROWS,
                    "items": { "type": "array", "items": { "anyOf": [{ "type": "string" }, { "type": "number" }] } },
                    "description": "table: the rows, each a cell per column."
                }
            },
            "required": ["kind", "title", "source"]
        })
    }

    fn deferred(&self) -> bool {
        true
    }

    fn execute<'a>(&'a self, args: Value, _context: &'a ToolContext) -> BoxFuture<'a, Result<ToolResult>> {
        Box::pin(async move {
            Ok(match build_result_view(args) {
                Ok(view) => ok(
                    shown_line(&view),
                    ToolResultMeta {
                        view: Some(view),
                        ..ToolResultMeta::default()
                    },
                ),
                Err(bad) => *bad,
            })
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tools::run_tool;
    use crate::tools::testing::chat_context;

    async fn show(args: Value) -> ToolResult {
        run_tool(&ShowTool, args, &chat_context().0, "c").await
    }

    fn with_base(extra: Value) -> Value {
        let mut base =
            json!({"title": "YTD returns", "source": "Exa web search", "source_url": "https://example.com/nvda"});
        for (k, v) in extra.as_object().unwrap() {
            base[k] = v.clone();
        }
        base
    }

    #[tokio::test]
    async fn draws_a_chart_telling_the_model_what_is_on_screen() {
        let out = show(with_base(json!({"kind": "chart", "chart_type": "bar", "labels": ["NVDA", "AMD"], "series": [{"name": "YTD", "values": [-32.5, 12.1]}], "unit": "%"}))).await;
        assert!(!out.is_error);
        assert!(
            out.content
                .contains("Shown to the user: a bar chart, \"YTD returns\" (source: Exa web search)")
        );
        assert_eq!(
            out.meta.view,
            Some(ResultView::Chart {
                title: "YTD returns".into(),
                source: ViewSource {
                    name: "Exa web search".into(),
                    url: Some("https://example.com/nvda".into())
                },
                chart_type: "bar".into(),
                labels: vec!["NVDA".into(), "AMD".into()],
                series: vec![Series {
                    name: "YTD".into(),
                    values: vec![-32.5, 12.1]
                }],
                unit: Some("%".into()),
            })
        );
    }

    #[tokio::test]
    async fn defaults_a_chart_to_a_line() {
        let out = show(with_base(
            json!({"kind": "chart", "labels": ["Jan", "Feb"], "series": [{"name": "NVDA", "values": [1, 2]}]}),
        ))
        .await;
        assert!(matches!(out.meta.view, Some(ResultView::Chart { ref chart_type, .. }) if chart_type == "line"));
    }

    #[tokio::test]
    async fn answers_a_malformed_call_with_what_to_fix_and_shows_nothing() {
        let short = show(with_base(
            json!({"kind": "chart", "labels": ["Jan", "Feb"], "series": [{"name": "NVDA", "values": [1]}]}),
        ))
        .await;
        assert!(short.is_error);
        assert!(short.content.contains("Series \"NVDA\" has 1 values for 2 labels."));
        let ragged = show(with_base(
            json!({"kind": "table", "columns": ["Ticker", "YTD"], "rows": [["NVDA"]]}),
        ))
        .await;
        assert!(ragged.content.contains("Row 1 has 1 cells for 2 columns."));
        let empty = show(with_base(json!({"kind": "stats"}))).await;
        assert!(empty.content.contains("Stats need at least one entry"));
        let unsourced = show(json!({"kind": "stats", "title": "x", "stats": [{"label": "a", "value": "1"}]})).await;
        assert!(unsourced.is_error);
        assert!([short, ragged, empty, unsourced].iter().all(|r| r.meta.view.is_none()));
    }

    #[tokio::test]
    async fn shows_figures_and_tables_as_they_were_sent_numbers_as_text() {
        let stats = show(with_base(json!({"kind": "stats", "stats": [{"label": "NVDA", "value": "-32.5%", "change": "-1.2% today"}], "as_of": "Nov 20, 2026"}))).await;
        assert!(
            matches!(stats.meta.view, Some(ResultView::Stats { ref as_of, ref stats, .. }) if as_of.as_deref() == Some("Nov 20, 2026") && stats[0].change.as_deref() == Some("-1.2% today"))
        );
        let table = show(with_base(
            json!({"kind": "table", "columns": ["Ticker", "Price"], "rows": [["NVDA", 125.53]]}),
        ))
        .await;
        assert!(
            matches!(table.meta.view, Some(ResultView::Table { ref rows, .. }) if rows[0] == vec!["NVDA".to_owned(), "125.53".to_owned()])
        );
        let number = show(with_base(
            json!({"kind": "stats", "stats": [{"label": "NVDA", "value": -32.5}]}),
        ))
        .await;
        assert!(matches!(number.meta.view, Some(ResultView::Stats { ref stats, .. }) if stats[0].value == "-32.5"));
    }

    #[tokio::test]
    async fn links_only_to_web_pages_and_asks_for_two_points_before_a_line() {
        let local = show(with_base(
            json!({"source_url": "file:///etc/passwd", "kind": "stats", "stats": [{"label": "a", "value": "1"}]}),
        ))
        .await;
        assert!(local.is_error);
        let point = show(with_base(
            json!({"kind": "chart", "labels": ["Q3"], "series": [{"name": "Rev", "values": [12]}]}),
        ))
        .await;
        assert!(point.content.contains("at least 2 labels"));
        let bar = show(with_base(json!({"kind": "chart", "chart_type": "bar", "labels": ["Q3"], "series": [{"name": "Rev", "values": [12]}]}))).await;
        assert!(!bar.is_error);
    }
}
