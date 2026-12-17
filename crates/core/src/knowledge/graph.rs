//! The knowledge graph's one bridge to GraphQLite (vendor/graphqlite): Cypher on the store's connection, parameters always
//! bound (`$name`, never written into the query), rows read as typed values. GraphQLite reports a failed query as an SQLite
//! error (`sqlite3_result_error`, BUSY kept as BUSY), so it arrives here as one. Nothing else in core calls `cypher()`.

use rusqlite::Connection;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};

use crate::{Error, Result};

/// Runs `cypher` with `params` (a JSON object); returns its rows, keyed by the names it RETURNs.
pub(crate) fn run_cypher(conn: &Connection, cypher: &str, params: Value) -> Result<Vec<Value>> {
    let out: Option<String> =
        conn.query_row("SELECT cypher(?1, ?2)", [cypher, &params.to_string()], |row| row.get(0))?;
    let Some(out) = out else { return Ok(vec![]) };
    match serde_json::from_str::<Value>(&out).map_err(|e| Error::Database(format!("graph result: {e}")))? {
        Value::Array(rows) => Ok(rows),
        // A write without RETURN answers with its counts, not rows.
        _ => Ok(vec![]),
    }
}

/// The links the graph holds, each with the parameters it is written with.
pub(crate) const DISCUSSED: &str = "DISCUSSED {name: $name}";
pub(crate) const INVITED: &str = "INVITED {name: $name}";
pub(crate) const RELATES: &str = "RELATES {type: $type, source: $source}";
pub(crate) const ABOUT: &str = "ABOUT";

/// Links two nodes by id, once: the same link written again changes nothing.
pub(crate) fn link_nodes(conn: &Connection, from: &str, to: &str, link: &str, mut params: Value) -> Result<()> {
    params["from"] = from.into();
    params["to"] = to.into();
    run_cypher(
        conn,
        &format!("MATCH (a {{id: $from}}), (b {{id: $to}}) MERGE (a)-[:{link}]->(b)"),
        params,
    )?;
    Ok(())
}

/// `run_cypher`, each row read as a `T`.
pub(crate) fn query_rows<T: DeserializeOwned>(conn: &Connection, cypher: &str, params: Value) -> Result<Vec<T>> {
    run_cypher(conn, cypher, params)?
        .into_iter()
        .map(|row| serde_json::from_value(row).map_err(|e| Error::Database(format!("graph row: {e}"))))
        .collect()
}

/// The `id` column of each row `cypher` returns.
pub(crate) fn query_ids(conn: &Connection, cypher: &str, params: Value) -> Result<Vec<String>> {
    #[derive(serde::Deserialize)]
    struct Row {
        id: String,
    }
    Ok(query_rows::<Row>(conn, cypher, params)?
        .into_iter()
        .map(|row| row.id)
        .collect())
}

/// A graph algorithm (`pageRank(0.85, 20)`): its result per node, each read as a `T` (the node's own `id` is its `user_id`).
pub(crate) fn run_algorithm<T: DeserializeOwned>(conn: &Connection, call: &str) -> Result<Vec<T>> {
    let Some(Value::Object(mut row)) = run_cypher(conn, &format!("RETURN {call} AS result"), json!({}))?.pop() else {
        return Err(Error::Database(format!("graph algorithm {call}: no result")));
    };
    let results = row
        .remove("result")
        .ok_or_else(|| Error::Database(format!("graph algorithm {call}: no result column")))?;
    serde_json::from_value(results).map_err(|e| Error::Database(format!("graph algorithm {call}: {e}")))
}
