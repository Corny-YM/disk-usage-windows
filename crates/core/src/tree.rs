//! The size tree of one scan.

/// Files under this size are folded into one [`NodeKind::Other`] per folder.
/// A profile has hundreds of thousands of them and none matters on its own.
pub const SMALL_FILE: u64 = 1024 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NodeKind {
    Dir,
    File,
    /// All the small files of a folder together. Has no name.
    Other,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Node {
    pub name: String,
    pub kind: NodeKind,
    /// Bytes taken on disk, descendants included.
    pub size: u64,
    /// Files below this node, or 1 for a file.
    pub files: u64,
    /// Largest first.
    pub children: Vec<Node>,
}

impl Node {
    pub fn file(name: String, size: u64) -> Self {
        Self {
            name,
            kind: NodeKind::File,
            size,
            files: 1,
            children: Vec::new(),
        }
    }

    pub fn other(files: u64, size: u64) -> Self {
        Self {
            name: String::new(),
            kind: NodeKind::Other,
            size,
            files,
            children: Vec::new(),
        }
    }

    /// A folder, with its totals taken from `children`.
    pub fn dir(name: String, mut children: Vec<Node>) -> Self {
        // By name too, so that two scans of the same files give the same tree.
        children.sort_unstable_by(|a, b| b.size.cmp(&a.size).then_with(|| a.name.cmp(&b.name)));
        children.shrink_to_fit();
        Self {
            name,
            kind: NodeKind::Dir,
            size: children.iter().map(|c| c.size).sum(),
            files: children.iter().map(|c| c.files).sum(),
            children,
        }
    }

    /// The node reached by following `names` down from here.
    pub fn find(&self, names: &[impl AsRef<str>]) -> Option<&Self> {
        names.iter().try_fold(self, |node, name| {
            node.children
                .iter()
                .find(|c| c.kind != NodeKind::Other && c.name == name.as_ref())
        })
    }

    /// Take out the node that `names` lead to, and its size out of every folder
    /// above it.
    pub fn remove(&mut self, names: &[impl AsRef<str>]) -> Option<Self> {
        let (first, rest) = names.split_first()?;
        let is_first = |c: &Self| c.kind != NodeKind::Other && c.name == first.as_ref();
        let index = self.children.iter().position(is_first)?;
        let removed = if rest.is_empty() {
            self.children.remove(index)
        } else {
            let removed = self.children[index].remove(rest)?;
            self.children.sort_by_key(|c| std::cmp::Reverse(c.size));
            removed
        };
        self.size -= removed.size;
        self.files -= removed.files;
        Some(removed)
    }

    /// False when the real name is not valid Unicode. `name` then does not lead
    /// back to the file, so the entry can be shown but not acted on.
    pub fn has_exact_name(&self) -> bool {
        self.kind != NodeKind::Other && !self.name.contains('\u{fffd}')
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_folder_sums_and_sorts_its_children() {
        let dir = Node::dir(
            "a".into(),
            vec![
                Node::other(10, 5),
                Node::file("big".into(), 100),
                Node::dir("b".into(), vec![Node::file("x".into(), 50)]),
            ],
        );
        assert_eq!((dir.size, dir.files), (155, 12));
        let names: Vec<_> = dir.children.iter().map(|c| c.name.as_str()).collect();
        assert_eq!(names, ["big", "b", ""]);
    }

    #[test]
    fn finds_by_name() {
        let deep = Node::dir("b".into(), vec![Node::file("x".into(), 5)]);
        let tree = Node::dir("a".into(), vec![deep, Node::other(1, 1)]);
        assert_eq!(tree.find(&["b", "x"]).unwrap().size, 5);
        assert_eq!(tree.find(&[] as &[&str]).unwrap().name, "a");
        assert!(tree.find(&["b", "y"]).is_none());
        assert!(tree.find(&[""]).is_none());
    }

    #[test]
    fn removing_takes_the_size_along() {
        let dir = |name: &str, children| Node::dir(name.into(), children);
        let deep = dir(
            "a",
            vec![Node::file("x".into(), 5), Node::file("y".into(), 2)],
        );
        let mut tree = dir("", vec![deep, Node::file("b".into(), 4), Node::other(3, 1)]);
        assert!(tree.remove(&["a", "z"]).is_none());
        assert!(tree.remove(&[] as &[&str]).is_none());
        assert_eq!(tree.remove(&["a", "x"]).unwrap().size, 5);
        assert_eq!((tree.size, tree.files), (7, 5));
        // Still the largest first.
        assert_eq!(tree.children[0].name, "b");
        assert_eq!(tree.find(&["a"]).unwrap().size, 2);
        assert_eq!(tree.remove(&["b"]).unwrap().files, 1);
        assert_eq!((tree.size, tree.children.len()), (3, 2));
    }

    #[test]
    fn broken_names_are_view_only() {
        assert!(Node::file("ổ đĩa".into(), 1).has_exact_name());
        assert!(!Node::file("a\u{fffd}".into(), 1).has_exact_name());
        assert!(!Node::other(2, 1).has_exact_name());
    }
}
