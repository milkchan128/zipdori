//! Folder view over an archive's flat entry list.
use crate::job::{millis, SharedArchive};
use serde::Serialize;
use sevenzip::Entry;
use std::collections::HashMap;
use std::path::PathBuf;

const SEARCH_LIMIT: usize = 5000;

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Row {
    pub path: String,
    pub name: String,
    pub is_dir: bool,
    pub size: u64,
    pub modified: Option<u64>,
    pub encrypted: bool,
}

struct Node {
    name: String,
    path: String,
    is_dir: bool,
    size: u64,
    modified: Option<u64>,
    encrypted: bool,
    /// Several entries can share one path.
    entries: Vec<u32>,
    children: Vec<usize>,
}

pub struct Tree {
    nodes: Vec<Node>,
    by_path: HashMap<String, usize>,
}

impl Tree {
    pub fn new(entries: &[Entry]) -> Self {
        let root = Node {
            name: String::new(),
            path: String::new(),
            is_dir: true,
            size: 0,
            modified: None,
            encrypted: false,
            entries: Vec::new(),
            children: Vec::new(),
        };
        let mut tree = Self { nodes: vec![root], by_path: HashMap::from([(String::new(), 0)]) };
        for e in entries {
            let mut chain = vec![0];
            let mut path = String::new();
            for part in e.path.split(['/', '\\']).filter(|p| !p.is_empty() && *p != ".") {
                if !path.is_empty() {
                    path.push('/');
                }
                path.push_str(part);
                chain.push(tree.child(*chain.last().unwrap(), part, &path));
            }
            let (Some(&last), true) = (chain.last(), chain.len() > 1) else { continue };
            for &i in &chain {
                if i != last {
                    // Folders are often implied rather than stored.
                    tree.nodes[i].is_dir = true;
                }
                tree.nodes[i].size += e.size;
            }
            let node = &mut tree.nodes[last];
            node.is_dir |= e.is_dir;
            node.modified = e.modified.and_then(millis);
            node.encrypted |= e.encrypted;
            node.entries.push(e.index);
        }
        tree
    }

    fn child(&mut self, parent: usize, name: &str, path: &str) -> usize {
        if let Some(&i) = self.by_path.get(path) {
            return i;
        }
        let i = self.nodes.len();
        self.nodes.push(Node {
            name: name.to_owned(),
            path: path.to_owned(),
            is_dir: false,
            size: 0,
            modified: None,
            encrypted: false,
            entries: Vec::new(),
            children: Vec::new(),
        });
        self.nodes[parent].children.push(i);
        self.by_path.insert(path.to_owned(), i);
        i
    }

    fn row(&self, i: usize) -> Row {
        let n = &self.nodes[i];
        Row {
            path: n.path.clone(),
            name: n.name.clone(),
            is_dir: n.is_dir,
            size: n.size,
            modified: n.modified,
            encrypted: n.encrypted,
        }
    }

    pub fn list(&self, dir: &str) -> Vec<Row> {
        let Some(&i) = self.by_path.get(dir) else { return Vec::new() };
        self.nodes[i].children.iter().map(|&c| self.row(c)).collect()
    }

    pub fn search(&self, text: &str) -> Vec<Row> {
        let text = text.to_lowercase();
        (1..self.nodes.len())
            .filter(|&i| self.nodes[i].name.to_lowercase().contains(&text))
            .take(SEARCH_LIMIT)
            .map(|i| self.row(i))
            .collect()
    }

    /// Entry indices of the items and everything below them.
    pub fn indices(&self, paths: &[String]) -> Vec<u32> {
        let mut stack: Vec<usize> = paths.iter().filter_map(|p| self.by_path.get(p).copied()).collect();
        let mut out = Vec::new();
        while let Some(i) = stack.pop() {
            out.extend(&self.nodes[i].entries);
            stack.extend(&self.nodes[i].children);
        }
        out
    }

    pub fn file_count(&self) -> usize {
        self.nodes.iter().filter(|n| !n.is_dir).count()
    }

    pub fn total_size(&self) -> u64 {
        self.nodes[0].size
    }
}

pub struct Browser {
    pub file: PathBuf,
    pub archive: SharedArchive,
    pub tree: Tree,
    pub zone: Option<Vec<u8>>,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(index: u32, path: &str, is_dir: bool, size: u64) -> Entry {
        Entry { index, path: path.into(), is_dir, size, packed_size: None, modified: None, encrypted: false }
    }

    #[test]
    fn builds_folders_that_are_not_stored() {
        let t = Tree::new(&[entry(0, "a\\b\\1.txt", false, 5), entry(1, "a/2.txt", false, 7), entry(2, "c", true, 0)]);
        let top = t.list("");
        assert_eq!(top.iter().map(|r| (r.name.as_str(), r.is_dir, r.size)).collect::<Vec<_>>(), [("a", true, 12), ("c", true, 0)]);
        assert_eq!(t.list("a").len(), 2);
        let mut i = t.indices(&["a".into()]);
        i.sort();
        assert_eq!(i, [0, 1]);
        assert_eq!(t.search("TXT").len(), 2);
        assert_eq!((t.file_count(), t.total_size()), (2, 12));
    }
}
