//! The graph as drawn: its nodes ranked and grouped by GraphQLite's algorithms, and the links between them.

use std::collections::{HashMap, HashSet};

use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use serde_json::json;

use super::entities::list_meetings_by_id;
use super::graph::{query_ids, query_rows, run_algorithm};
use super::pages::match_known;
use crate::Result;
use crate::memories::is_memory_on;

/// Most nodes one graph view draws (the most central first).
const MAX_DRAWN: i64 = 300;
/// GraphQLite's algorithms as the view runs them: PageRank (damping, iterations) and Louvain (resolution).
const PAGERANK: &str = "pageRank(0.85, 20)";
const LOUVAIN: &str = "louvain(1.0)";

/// One node: an entity, a meeting (by its current title) or a memory linked to an entity.
#[derive(Debug, Serialize)]
#[serde(rename_all = "snake_case")]
pub struct GraphNode {
    pub id: String,
    pub label: String,
    /// An entity kind, `meeting` or `fact`.
    pub kind: String,
    /// PageRank: how central it is.
    pub rank: f64,
    /// Its Louvain community.
    pub group: i64,
}

/// One link: a relation's name, `discussed` (a meeting) or `about` (a memory).
#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct GraphEdge {
    pub source: String,
    pub target: String,
    pub relation: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "snake_case")]
pub struct GraphView {
    /// Most central first.
    pub nodes: Vec<GraphNode>,
    pub edges: Vec<GraphEdge>,
}

/// A node before ranking: its id, what it shows and what it is.
#[derive(Deserialize)]
struct Drawn {
    id: String,
    label: String,
    kind: String,
}

/// Every drawable node: entities, the memories about them (while Memory is on), and meetings by their title now.
fn list_drawable(conn: &Connection) -> Result<Vec<Drawn>> {
    let memory_on = is_memory_on(conn)?;
    let mut nodes: Vec<Drawn> = query_rows(
        conn,
        &format!(
            "{} WHERE e.kind IS NOT NULL RETURN DISTINCT e.id AS id, e.name AS label, e.kind AS kind",
            match_known(memory_on)
        ),
        json!({}),
    )?;
    if memory_on {
        nodes.extend(query_rows::<Drawn>(
            conn,
            "MATCH (f:Fact)-[:ABOUT]->() RETURN DISTINCT f.id AS id, f.text AS label, 'fact' AS kind",
            json!({}),
        )?);
    }
    let ids = query_ids(conn, "MATCH (m:Meeting) RETURN m.id AS id", json!({}))?;
    nodes.extend(list_meetings_by_id(conn, &ids)?.into_iter().map(|m| Drawn {
        id: m.id.0,
        label: m.title,
        kind: "meeting".into(),
    }));
    Ok(nodes)
}

/// The ids within two links of `focus`, itself included.
fn find_neighbourhood(conn: &Connection, focus: &str) -> Result<HashSet<String>> {
    let near = query_ids(
        conn,
        "MATCH ({id: $id})-[*1..2]-(n) RETURN DISTINCT n.id AS id",
        json!({ "id": focus }),
    )?;
    Ok(near.into_iter().chain([focus.to_string()]).collect())
}

/// The graph around `focus` (two links out), or its most central `limit` nodes, with the links between them.
pub fn get_knowledge_graph(conn: &Connection, focus: Option<&str>, limit: i64) -> Result<GraphView> {
    #[derive(Deserialize)]
    struct Score {
        user_id: String,
        score: f64,
    }
    #[derive(Deserialize)]
    struct Community {
        user_id: String,
        community: i64,
    }
    let rank: HashMap<String, f64> = run_algorithm::<Score>(conn, PAGERANK)?
        .into_iter()
        .map(|s| (s.user_id, s.score))
        .collect();
    let group: HashMap<String, i64> = run_algorithm::<Community>(conn, LOUVAIN)?
        .into_iter()
        .map(|c| (c.user_id, c.community))
        .collect();
    let near = focus.map(|id| find_neighbourhood(conn, id)).transpose()?;
    let mut nodes: Vec<GraphNode> = list_drawable(conn)?
        .into_iter()
        .filter(|n| near.as_ref().is_none_or(|near| near.contains(&n.id)))
        .map(|n| GraphNode {
            rank: rank.get(&n.id).copied().unwrap_or(0.0),
            group: group.get(&n.id).copied().unwrap_or(0),
            id: n.id,
            label: n.label,
            kind: n.kind,
        })
        .collect();
    nodes.sort_by(|a, b| b.rank.total_cmp(&a.rank));
    nodes.truncate(limit.clamp(1, MAX_DRAWN) as usize);
    let shown: Vec<&str> = nodes.iter().map(|n| n.id.as_str()).collect();
    let edges = query_rows::<GraphEdge>(
        conn,
        "MATCH (a)-[r]->(b) WHERE a.id IN $ids AND b.id IN $ids
         RETURN DISTINCT a.id AS source, b.id AS target, coalesce(r.type, toLower(type(r))) AS relation",
        json!({ "ids": shown }),
    )?;
    Ok(GraphView { nodes, edges })
}
