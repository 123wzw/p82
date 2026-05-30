use roaring::RoaringBitmap;

#[derive(Debug, Clone)]
pub struct BitmapIndex {
    inner: RoaringBitmap,
}

impl BitmapIndex {
    pub fn new() -> Self {
        Self {
            inner: RoaringBitmap::new(),
        }
    }

    pub fn from_bitmap(bitmap: RoaringBitmap) -> Self {
        Self { inner: bitmap }
    }

    pub fn insert(&mut self, id: u32) {
        self.inner.insert(id);
    }

    pub fn remove(&mut self, id: u32) {
        self.inner.remove(id);
    }

    pub fn contains(&self, id: u32) -> bool {
        self.inner.contains(id)
    }

    pub fn is_empty(&self) -> bool {
        self.inner.is_empty()
    }

    pub fn len(&self) -> u64 {
        self.inner.len()
    }

    pub fn iter(&self) -> impl Iterator<Item = u32> + '_ {
        self.inner.iter()
    }

    pub fn union(&self, other: &BitmapIndex) -> BitmapIndex {
        BitmapIndex {
            inner: &self.inner | &other.inner,
        }
    }

    pub fn intersection(&self, other: &BitmapIndex) -> BitmapIndex {
        BitmapIndex {
            inner: &self.inner & &other.inner,
        }
    }

    pub fn difference(&self, other: &BitmapIndex) -> BitmapIndex {
        BitmapIndex {
            inner: &self.inner - &other.inner,
        }
    }

    pub fn symmetric_difference(&self, other: &BitmapIndex) -> BitmapIndex {
        BitmapIndex {
            inner: &self.inner ^ &other.inner,
        }
    }

    pub fn union_assign(&mut self, other: &BitmapIndex) {
        self.inner |= &other.inner;
    }

    pub fn intersection_assign(&mut self, other: &BitmapIndex) {
        self.inner &= &other.inner;
    }

    pub fn difference_assign(&mut self, other: &BitmapIndex) {
        self.inner -= &other.inner;
    }

    pub fn into_inner(self) -> RoaringBitmap {
        self.inner
    }

    pub fn as_inner(&self) -> &RoaringBitmap {
        &self.inner
    }
}

impl Default for BitmapIndex {
    fn default() -> Self {
        Self::new()
    }
}

impl From<RoaringBitmap> for BitmapIndex {
    fn from(bitmap: RoaringBitmap) -> Self {
        Self::from_bitmap(bitmap)
    }
}

impl From<Vec<u32>> for BitmapIndex {
    fn from(ids: Vec<u32>) -> Self {
        Self {
            inner: ids.into_iter().collect(),
        }
    }
}

impl FromIterator<u32> for BitmapIndex {
    fn from_iter<T: IntoIterator<Item = u32>>(iter: T) -> Self {
        Self {
            inner: iter.into_iter().collect(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_bitmap_basic() {
        let mut bitmap = BitmapIndex::new();
        bitmap.insert(1);
        bitmap.insert(2);
        bitmap.insert(3);

        assert_eq!(bitmap.len(), 3);
        assert!(bitmap.contains(1));
        assert!(bitmap.contains(2));
        assert!(bitmap.contains(3));
        assert!(!bitmap.contains(4));

        bitmap.remove(2);
        assert_eq!(bitmap.len(), 2);
        assert!(!bitmap.contains(2));
    }

    #[test]
    fn test_bitmap_set_operations() {
        let a: BitmapIndex = vec![1, 2, 3, 4].into();
        let b: BitmapIndex = vec![3, 4, 5, 6].into();

        let union = a.union(&b);
        assert_eq!(union.len(), 6);

        let intersection = a.intersection(&b);
        assert_eq!(intersection.len(), 2);
        assert!(intersection.contains(3));
        assert!(intersection.contains(4));

        let difference = a.difference(&b);
        assert_eq!(difference.len(), 2);
        assert!(difference.contains(1));
        assert!(difference.contains(2));
    }
}
