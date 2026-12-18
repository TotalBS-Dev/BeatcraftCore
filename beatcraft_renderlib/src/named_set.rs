use ahash::{HashMap, HashMapExt};
use crate::light_mesh::Rename;

#[derive(Clone, Debug, Default)]
pub struct Named<T> {
    pub name: String,
    pub data: T,
}

/// Insertion-ordered set of uniquely named items.
#[derive(Clone, Debug)]
pub struct NamedSet<T> {
    data: Vec<Named<T>>,
    /// name -> index into `data`
    names: HashMap<String, usize>,
}

#[derive(thiserror::Error, Clone, Copy, Debug, PartialEq, Eq)]
pub enum RenameError {
    #[error("Old name not found")]
    NotFound,
    #[error("New name already exists")]
    NameTaken,
}

impl<T> Default for NamedSet<T> {
    fn default() -> Self {
        Self { data: Vec::new(), names: HashMap::new() }
    }
}

impl<T> NamedSet<T> {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn len(&self) -> usize {
        self.data.len()
    }

    pub fn is_empty(&self) -> bool {
        self.data.is_empty()
    }

    pub fn contains(&self, name: &str) -> bool {
        self.names.contains_key(name)
    }

    pub fn index_of(&self, name: &str) -> Option<usize> {
        self.names.get(name).copied()
    }

    pub fn get(&self, name: &str) -> Option<&T> {
        self.index_of(name).map(|i| &self.data[i].data)
    }

    /// Only the data is mutable; names change through `rename`.
    pub fn get_mut(&mut self, name: &str) -> Option<&mut T> {
        let i = self.index_of(name)?;
        Some(&mut self.data[i].data)
    }

    pub fn get_index(&self, index: usize) -> Option<&Named<T>> {
        self.data.get(index)
    }

    pub fn iter(&self) -> std::slice::Iter<'_, Named<T>> {
        self.data.iter()
    }

    pub fn iter_mut(&mut self) -> impl Iterator<Item = (&str, &mut T)> {
        self.data
            .iter_mut()
            .map(|n| {
                (n.name.as_str(), &mut n.data)
            })
    }

    pub fn keys(&self) -> impl Iterator<Item = &str> {
        self.data.iter().map(|n| n.name.as_str())
    }

    pub fn values(&self) -> impl Iterator<Item = &T> {
        self.data.iter().map(|n| &n.data)
    }

    /// If the name already exists, it is overwritten and the old value is returned.
    pub fn insert(&mut self, item: Named<T>) -> Option<T> {
        if let Some(i) = self.index_of(&item.name) {
            let mut data = item.data;
            std::mem::swap(&mut self.data[i].data, &mut data);
            return Some(data);
        }
        let index = self.data.len();
        self.names.insert(item.name.clone(), index);
        self.data.push(item);
        None
    }

    pub fn insert_with_name(&mut self, name: String, data: T) -> Option<T> {
        self.insert(Named { name, data })
    }

    pub fn retain(&mut self, mut keep: impl FnMut(&str, &T) -> bool) {
        let names = &mut self.names;
        let mut removed = false;
        self.data.retain(|item| {
            let k = keep(&item.name, &item.data);
            if !k {
                names.remove(item.name.as_str());
                removed = true;
            }
            k
        });
        if removed {
            for (i, item) in self.data.iter().enumerate() {
                if let Some(slot) = names.get_mut(item.name.as_str()) {
                    *slot = i;
                }
            }
        }
    }

    pub fn retain_mut(&mut self, mut keep: impl FnMut(&str, &mut T) -> bool) {
        let names = &mut self.names;
        let mut removed = false;
        self.data.retain_mut(|item| {
            let k = keep(&item.name, &mut item.data);
            if !k {
                names.remove(item.name.as_str());
                removed = true;
            }
            k
        });
        if removed {
            for (i, item) in self.data.iter().enumerate() {
                if let Some(slot) = names.get_mut(item.name.as_str()) {
                    *slot = i;
                }
            }
        }
    }

    pub fn rename(&mut self, swap: Rename<impl AsRef<str>>) -> Result<(), RenameError> {
        let from = swap.from.as_ref();
        let to = swap.to.as_ref();
        let index = self.index_of(from).ok_or(RenameError::NotFound)?;
        if from == to {
            return Ok(());
        }
        if self.contains(to) {
            return Err(RenameError::NameTaken);
        }
        self.names.remove(from);
        self.names.insert(to.to_string(), index);
        self.data[index].name = to.to_string();
        Ok(())
    }

    /// O(1), but moves the last item into the removed slot.
    pub fn swap_remove(&mut self, name: &str) -> Option<Named<T>> {
        let index = self.names.remove(name)?;
        let item = self.data.swap_remove(index);
        if let Some(moved) = self.data.get(index) {
            if let Some(i) = self.names.get_mut(&moved.name) {
                *i = index;
            }
        }
        Some(item)
    }

    /// O(n), but keeps the order.
    pub fn shift_remove(&mut self, name: &str) -> Option<Named<T>> {
        let index = self.names.remove(name)?;
        let item = self.data.remove(index);
        for i in self.names.values_mut() {
            if *i > index {
                *i -= 1;
            }
        }
        Some(item)
    }

    pub fn for_each_mut(&mut self, mut f: impl FnMut(NamedMut<'_, T>)) {
        let names = &mut self.names;
        for (index, Named { name, data }) in self.data.iter_mut().enumerate() {
            f(NamedMut { name, data, names: &mut *names, index });
        }
    }
}

pub struct NamedMut<'a, T> {
    pub data: &'a mut T,
    name: &'a mut String,
    names: &'a mut HashMap<String, usize>,
    index: usize,
}

impl<T> NamedMut<'_, T> {
    pub fn name(&self) -> &str {
        self.name
    }

    /// Renames the item and updates the set's name index.
    pub fn set_name(&mut self, new: impl Into<String>) -> Result<(), RenameError> {
        let new = new.into();
        if *self.name == new {
            return Ok(());
        }
        if self.names.contains_key(&new) {
            return Err(RenameError::NameTaken);
        }
        self.names.remove(self.name.as_str());
        self.names.insert(new.clone(), self.index);
        *self.name = new;
        Ok(())
    }
}

/// A duplicate name replaces the earlier data but keeps its position.
impl<T, F: Into<T>> FromIterator<(String, F)> for NamedSet<T> {
    fn from_iter<I: IntoIterator<Item = (String, F)>>(iter: I) -> Self {
        let mut set = Self::new();
        for (name, data) in iter {
            match set.get_mut(&name) {
                Some(slot) => *slot = data.into(),
                None => {
                    set.names.insert(name.clone(), set.data.len());
                    set.data.push(Named { name, data: data.into() });
                }
            }
        }
        set
    }
}

impl<T, I: Into<T>> From<(String, I)> for Named<T> {
    fn from(value: (String, I)) -> Self {
        Self {
            name: value.0,
            data: value.1.into(),
        }
    }
}

impl<T, F: From<T>> From<Named<T>> for (String, F) {
    fn from(value: Named<T>) -> Self {
        (value.name, F::from(value.data))
    }
}

impl<T, I: IntoIterator<Item = (String, T)>> From<I> for NamedSet<T> {
    fn from(iter: I) -> Self {
        iter.into_iter().collect()
    }
}

impl<T> IntoIterator for NamedSet<T> {
    type Item = Named<T>;
    type IntoIter = std::vec::IntoIter<Named<T>>;

    fn into_iter(self) -> Self::IntoIter {
        self.data.into_iter()
    }
}

impl<'a, T> IntoIterator for &'a NamedSet<T> {
    type Item = &'a Named<T>;
    type IntoIter = std::slice::Iter<'a, Named<T>>;

    fn into_iter(self) -> Self::IntoIter {
        self.data.iter()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn set(names: &[&str]) -> NamedSet<usize> {
        let mut s = NamedSet::new();
        for (i, n) in names.iter().enumerate() {
            s.insert(Named { name: n.to_string(), data: i });
        }
        s
    }

    #[test]
    fn rename_updates_index() {
        let mut s = set(&["a", "b"]);
        assert_eq!(s.rename(Rename::new("a", "b")), Err(RenameError::NameTaken));
        assert_eq!(s.rename(Rename::new("x", "y")), Err(RenameError::NotFound));
        s.rename(Rename::new("a", "c")).unwrap();
        assert!(!s.contains("a"));
        assert_eq!(s.index_of("c"), Some(0));
        assert_eq!(s.get_index(0).unwrap().name, "c");
    }

    #[test]
    fn removal_keeps_indices_valid() {
        let mut s = set(&["a", "b", "c", "d"]);
        s.swap_remove("a");
        s.shift_remove("b");
        for (i, item) in s.iter().enumerate() {
            assert_eq!(s.index_of(&item.name), Some(i));
        }
        assert_eq!(s.len(), 2);
    }
}