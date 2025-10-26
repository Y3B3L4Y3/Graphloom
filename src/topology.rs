use crate::error::{GraphError, Result};
use crate::graph::Graph;

pub fn topological_sort(graph: &Graph) -> Result<Vec<u16>> {
    let node_ids: Vec<u16> = graph.nodes.iter().map(|n| n.id).collect();
    let max_id = node_ids.iter().copied().max().unwrap_or(0) as usize + 1;

    let mut in_degree = vec![0u32; max_id];
    for node in &graph.nodes {
        let incoming = graph.incoming_edges(node.id);
        in_degree[node.id as usize] = incoming.len() as u32;
    }

    let mut queue: Vec<u16> = Vec::new();
    for &nid in &node_ids {
        if in_degree[nid as usize] == 0 {
            queue.push(nid);
        }
    }

    let mut sorted = Vec::with_capacity(node_ids.len());
    let mut visited = 0usize;

    while let Some(nid) = queue.pop() {
        sorted.push(nid);
        visited += 1;

        for succ in graph.successors(nid) {
            let deg = &mut in_degree[succ as usize];
            *deg = deg.saturating_sub(1);
            if *deg == 0 {
                queue.push(succ);
            }
        }
    }

    if visited != node_ids.len() {
        return Err(GraphError::CyclicGraph);
    }

    Ok(sorted)
}

pub fn compute_levels(graph: &Graph, order: &[u16]) -> Vec<(u16, u32)> {
    let max_id = order.iter().copied().max().unwrap_or(0) as usize + 1;
    let mut level = vec![0u32; max_id];

    for &nid in order {
        let max_pred = graph
            .predecessors(nid)
            .iter()
            .map(|&p| level.get(p as usize).copied().unwrap_or(0))
            .max()
            .unwrap_or(0);
        level[nid as usize] = if graph.incoming_edges(nid).is_empty() {
            0
        } else {
            max_pred + 1
        };
    }

    order
        .iter()
        .map(|&nid| (nid, level[nid as usize]))
        .collect()
}

pub fn validate_dag(graph: &Graph) -> Result<()> {
    topological_sort(graph)?;
    Ok(())
}

pub fn reachable_from(graph: &Graph, start: u16) -> Vec<u16> {
    let max_id = graph.nodes.iter().map(|n| n.id).max().unwrap_or(0) as usize + 1;
    let mut visited = vec![false; max_id];
    let mut stack = vec![start];
    let mut result = Vec::new();

    while let Some(nid) = stack.pop() {
        let idx = nid as usize;
        if idx >= visited.len() || visited[idx] {
            continue;
        }
        visited[idx] = true;
        result.push(nid);

        for succ in graph.successors(nid) {
            if (succ as usize) < visited.len() && !visited[succ as usize] {
                stack.push(succ);
            }
        }
    }

    result
}

pub fn compute_depth(graph: &crate::graph::Graph, node_id: u16) -> usize {
    let preds = graph.predecessors(node_id);
    if preds.is_empty() {
        return 0;
    }
    preds
        .iter()
        .map(|&p| compute_depth(graph, p) + 1)
        .max()
        .unwrap_or(0)
}
