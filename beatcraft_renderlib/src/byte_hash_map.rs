use std::hash::{BuildHasher, Hash, Hasher};

use ahash::RandomState;
use glam::{Vec2, Vec3};
use hashbrown::{hash_table::Entry, HashTable};
use crate::mesh::{ComputeNormalData, ComputeVertexData};

pub(crate) trait ByteHash: Clone + PartialEq {
    fn hash(&self, hasher: &mut impl Hasher) -> ();
}

impl ByteHash for f32 {
    fn hash(&self, hasher: &mut impl Hasher) -> () {
        self.to_bits().hash(hasher)
    }
}

impl<T: ByteHash> ByteHash for Option<T> {
    fn hash(&self, hasher: &mut impl Hasher) -> () {
        match self {
            None => 0.hash(hasher),
            Some(t) => {
                1.hash(hasher);
                t.hash(hasher);
            }
        }
    }
}

impl ByteHash for Vec2 {
    fn hash(&self, hasher: &mut impl Hasher) -> () {
        self.x.hash(hasher);
        self.y.hash(hasher);
    }
}

impl ByteHash for Vec3 {
    fn hash(&self, hasher: &mut impl Hasher) -> () {
        self.x.hash(hasher);
        self.y.hash(hasher);
        self.z.hash(hasher);
    }
}

impl ByteHash for ComputeVertexData {
    fn hash(&self, hasher: &mut impl Hasher) -> () {
        self.points.hash(hasher);
        self.function.hash(hasher);
        self.delta.hash(hasher);
        self.x.hash(hasher);
        self.y.hash(hasher);
        self.z.hash(hasher);
    }
}

impl ByteHash for ComputeNormalData {
    fn hash(&self, hasher: &mut impl Hasher) -> () {
        self.points.hash(hasher);
    }
}


#[derive(Clone, Debug)]
pub(crate) struct ByteHashMap<K: ByteHash, V> {
    hash_table: HashTable<(K, V)>,
    state: RandomState,
}

fn hash_of<K: ByteHash>(state: &RandomState, key: &K) -> u64 {
    let mut hasher = state.build_hasher();
    key.hash(&mut hasher);
    hasher.finish()
}

impl<K: ByteHash, V> Default for ByteHashMap<K, V> {
    fn default() -> Self {
        Self {
            hash_table: HashTable::new(),
            state: RandomState::new(),
        }
    }
}

impl<K: ByteHash, V> ByteHashMap<K, V> {
    pub fn new() -> Self {
        Self::default()
    }

    // pub fn len(&self) -> usize {
    //     self.hash_table.len()
    // }
    //
    // pub fn is_empty(&self) -> bool {
    //     self.hash_table.is_empty()
    // }
    //
    // pub fn clear(&mut self) {
    //     self.hash_table.clear();
    // }
    //
    // pub fn get(&self, key: &K) -> Option<&V> {
    //     self.hash_table
    //         .find(hash_of(&self.state, key), |(k, _)| k == key)
    //         .map(|(_, v)| v)
    // }
    // 
    // pub fn get_mut(&mut self, key: &K) -> Option<&mut V> {
    //     let hash = hash_of(&self.state, key);
    //     self.hash_table
    //         .find_mut(hash, |(k, _)| k == key)
    //         .map(|(_, v)| v)
    // }
    // 
    // pub fn contains_key(&self, key: &K) -> bool {
    //     self.get(key).is_some()
    // }

    pub(crate) fn entry(&mut self, key: &K) -> Entry<'_, (K, V)> {
        let state = &self.state;
        self.hash_table.entry(
            hash_of(state, key),
            |(k, _)| k == key,
            |(k, _)| hash_of(state, k),
        )
    }

    // /// Returns the previous value, if any.
    // pub fn insert(&mut self, key: K, value: V) -> Option<V> {
    //     match self.entry(&key) {
    //         Entry::Occupied(mut e) => Some(std::mem::replace(&mut e.get_mut().1, value)),
    //         Entry::Vacant(e) => {
    //             e.insert((key, value));
    //             None
    //         }
    //     }
    // }

    // pub fn get_or_insert_with(&mut self, key: K, make: impl FnOnce() -> V) -> &mut V {
    //     let slot = match self.entry(&key) {
    //         Entry::Occupied(e) => e.into_mut(),
    //         Entry::Vacant(e) => e.insert((key, make())).into_mut(),
    //     };
    //     &mut slot.1
    // }
    // 
    // pub fn remove(&mut self, key: &K) -> Option<V> {
    //     let hash = hash_of(&self.state, key);
    //     let entry = self.hash_table.find_entry(hash, |(k, _)| k == key).ok()?;
    //     Some(entry.remove().0 .1)
    // }
}

/// Length prefix keeps adjacent sequences from running together.
impl<T: ByteHash> ByteHash for Vec<T> {
    fn hash(&self, hasher: &mut impl Hasher) {
        hasher.write_usize(self.len());
        for item in self {
            item.hash(hasher);
        }
    }
}