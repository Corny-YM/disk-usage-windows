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
    /// When a file in here was last written or put here, in Unix time. `None`
    /// when unknown, as in every tree that comes from the history.
    pub changed: Option<i64>,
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
            changed: None,
            children: Vec::new(),
        }
    }

    pub fn other(files: u64, size: u64) -> Self {
        Self {
            name: String::new(),
            kind: NodeKind::Other,
            size,
            files,
            changed: None,
            children: Vec::new(),
        }
    }

    pub fn changed_at(mut self, changed: Option<i64>) -> Self {
        self.changed = changed;
        self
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
            changed: children.iter().filter_map(|c| c.changed).max(),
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

    /// Only `files` files of `size` bytes are left in the folder that `names`
    /// lead to; which ones is not known. Returns how many bytes less that is.
    pub fn thin_out(&mut self, names: &[impl AsRef<str>], files: u64, size: u64) -> Option<u64> {
        let Some((first, rest)) = names.split_first() else {
            let less = self.size.saturating_sub(size);
            (self.size, self.files) = (size, files);
            self.children = if files == 0 {
                Vec::new()
            } else {
                vec![Self::other(files, size)]
            };
            return Some(less);
        };
        let is_first = |c: &&mut Self| c.kind != NodeKind::Other && c.name == first.as_ref();
        let child = self.children.iter_mut().find(is_first)?;
        let (old_size, old_files) = (child.size, child.files);
        let less = child.thin_out(rest, files, size)?;
        self.size = self.size - old_size + child.size;
        self.files = self.files - old_files + child.files;
        self.children.sort_by_key(|c| std::cmp::Reverse(c.size));
        Some(less)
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
    fn a_folder_is_as_new_as_the_newest_file_in_it() {
        let old = Node::dir("old".into(), vec![Node::file("x".into(), 9)]);
        assert_eq!(old.changed, None);
        let new = vec![Node::other(2, 1).changed_at(Some(7)), old];
        let file = Node::file("y".into(), 5).changed_at(Some(5));
        let dir = Node::dir("a".into(), vec![Node::dir("b".into(), new), file]);
        assert_eq!(dir.changed, Some(7));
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

    #[test]
    fn a_folder_can_lose_some_of_its_files() {
        let cache = vec![Node::file("a".into(), 60), Node::other(9, 40)];
        let mut top = Node::dir(
            "top".into(),
            vec![Node::dir("cache".into(), cache), Node::file("b".into(), 50)],
        );
        assert_eq!(top.thin_out(&["cache"], 2, 30), Some(70));
        assert_eq!((top.size, top.files), (80, 3));
        assert_eq!(top.children[1].children, [Node::other(2, 30)]);
        assert_eq!(top.thin_out(&["cache"], 0, 0), Some(30));
        assert!(top.find(&["cache"]).unwrap().children.is_empty());
        assert_eq!(top.thin_out(&["gone"], 0, 0), None);
        assert_eq!((top.size, top.files), (50, 1));
    }
}
