//! Generic vector wrapper.
//!
//! Ported from: lib/marisa/grimoire/vector/vector.h
//!
//! This module provides a custom vector implementation that supports
//! serialization and memory mapping operations.

use crate::grimoire::io::{Mapper, Reader, Writer};

/// How many bytes `Vector::read()` allocates at a time.
const READ_CHUNK_BYTES: usize = 1 << 20;

/// Converts the byte size stored in a file into a number of elements.
///
/// As in the C++ implementation, the size must be a multiple of the element size.
fn element_count(total_size: u64, elem_size: usize) -> std::io::Result<usize> {
    let total_size = usize::try_from(total_size).ok();
    match total_size {
        Some(size) if size % elem_size == 0 => Ok(size / elem_size),
        _ => Err(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "invalid vector size",
        )),
    }
}

/// Generic vector for internal use with serialization support.
///
/// This vector is similar to std::Vec but with additional features
/// for memory mapping and serialization. It uses Copy/Clone trait
/// bounds to ensure safe serialization.
///
/// The elements either live in an owned `Vec<T>` or, after `Vector::map()`,
/// are borrowed directly from the memory held by a [`Mapper`]. Mapped vectors
/// are always fixed.
pub struct Vector<T: Copy> {
    data: Storage<T>,
    fixed: bool,
}

/// Backing storage of a [`Vector`].
enum Storage<T: Copy> {
    /// Elements owned by the vector.
    Owned(Vec<T>),
    /// Elements that live in mapped memory.
    ///
    /// Corresponds to `const_objs_` in the C++ implementation. The pointer is
    /// non-null, aligned for `T`, and valid for `len` elements for as long as
    /// the memory behind the `Mapper` it was created from is alive.
    Mapped { ptr: *const T, len: usize },
}

// SAFETY: `Storage::Mapped` is a read-only view, equivalent to `&[T]`, so it can
// be sent or shared across threads whenever `&[T]` can. `Owned` is a `Vec<T>`.
unsafe impl<T: Copy + Send + Sync> Send for Storage<T> {}
unsafe impl<T: Copy + Sync> Sync for Storage<T> {}

impl<T: Copy> Storage<T> {
    /// Returns the owned vector for modification.
    ///
    /// Mapped vectors are always fixed, so callers have already rejected them.
    #[inline]
    fn owned_mut(&mut self) -> &mut Vec<T> {
        match self {
            Storage::Owned(data) => data,
            Storage::Mapped { .. } => panic!("Cannot modify mapped vector"),
        }
    }
}

impl<T: Copy> Vector<T> {
    /// Creates a new empty vector.
    #[inline]
    pub fn new() -> Self {
        Vector {
            data: Storage::Owned(Vec::new()),
            fixed: false,
        }
    }

    /// Pushes a value onto the end of the vector.
    ///
    /// # Panics
    ///
    /// Panics if the vector is fixed.
    #[inline]
    pub fn push_back(&mut self, value: T) {
        assert!(!self.fixed, "Cannot modify fixed vector");
        self.data.owned_mut().push(value);
    }

    /// Removes the last element from the vector.
    ///
    /// # Panics
    ///
    /// Panics if the vector is empty or fixed.
    #[inline]
    pub fn pop_back(&mut self) {
        assert!(!self.fixed, "Cannot modify fixed vector");
        assert!(!self.empty(), "Cannot pop from empty vector");
        self.data.owned_mut().pop();
    }

    /// Resizes the vector to the given size, filling with default values.
    ///
    /// # Panics
    ///
    /// Panics if the vector is fixed.
    #[inline]
    pub fn resize(&mut self, size: usize, value: T) {
        assert!(!self.fixed, "Cannot modify fixed vector");
        self.data.owned_mut().resize(size, value);
    }

    /// Reserves capacity for at least `additional` more elements.
    ///
    /// # Panics
    ///
    /// Panics if the vector is fixed.
    #[inline]
    pub fn reserve(&mut self, capacity: usize) {
        assert!(!self.fixed, "Cannot modify fixed vector");
        self.data.owned_mut().reserve(capacity);
    }

    /// Shrinks the capacity to match the size.
    #[inline]
    pub fn shrink(&mut self) {
        assert!(!self.fixed, "Cannot modify fixed vector");
        self.data.owned_mut().shrink_to_fit();
    }

    /// Fixes the vector, preventing further modifications.
    #[inline]
    pub fn fix(&mut self) {
        self.fixed = true;
    }

    /// Returns the number of elements in the vector.
    #[inline]
    pub fn size(&self) -> usize {
        self.as_slice().len()
    }

    /// Returns the capacity of the vector.
    #[inline]
    pub fn capacity(&self) -> usize {
        match &self.data {
            Storage::Owned(data) => data.capacity(),
            // Nothing is allocated for mapped memory (same as C++).
            Storage::Mapped { .. } => 0,
        }
    }

    /// Returns true if the vector is empty.
    #[inline]
    pub fn empty(&self) -> bool {
        self.as_slice().is_empty()
    }

    /// Returns true if the vector is fixed.
    #[inline]
    pub fn fixed(&self) -> bool {
        self.fixed
    }

    /// Returns the total size in bytes.
    #[inline]
    pub fn total_size(&self) -> usize {
        std::mem::size_of::<T>() * self.size()
    }

    /// Returns the I/O size needed for serialization.
    #[inline]
    pub fn io_size(&self) -> usize {
        std::mem::size_of::<u64>() + ((self.total_size() + 7) & !0x07)
    }

    /// Accesses an element by index (const version).
    #[inline]
    pub fn get(&self, index: usize) -> Option<&T> {
        self.as_slice().get(index)
    }

    /// Accesses an element by index (mutable version).
    ///
    /// # Panics
    ///
    /// Panics if the vector is fixed.
    #[inline]
    pub fn get_mut(&mut self, index: usize) -> Option<&mut T> {
        assert!(!self.fixed, "Cannot modify fixed vector");
        self.data.owned_mut().get_mut(index)
    }

    /// Returns a reference to the last element, or None if empty.
    #[inline]
    pub fn back(&self) -> Option<&T> {
        self.as_slice().last()
    }

    /// Returns a mutable reference to the last element, or None if empty.
    #[inline]
    pub fn back_mut(&mut self) -> Option<&mut T> {
        assert!(!self.fixed, "Cannot modify fixed vector");
        self.data.owned_mut().last_mut()
    }

    /// Returns the vector as an immutable slice.
    #[inline]
    pub fn as_slice(&self) -> &[T] {
        match &self.data {
            Storage::Owned(data) => data,
            // SAFETY: guaranteed by the invariant documented on `Storage::Mapped`.
            Storage::Mapped { ptr, len } => unsafe { std::slice::from_raw_parts(*ptr, *len) },
        }
    }

    /// Returns the vector as a mutable slice.
    ///
    /// # Panics
    ///
    /// Panics if the vector is fixed.
    #[inline]
    pub fn as_mut_slice(&mut self) -> &mut [T] {
        assert!(!self.fixed, "Cannot modify fixed vector");
        self.data.owned_mut()
    }

    /// Clears the vector.
    #[inline]
    pub fn clear(&mut self) {
        *self = Vector::new();
    }

    /// Swaps the contents of two vectors.
    #[inline]
    pub fn swap(&mut self, other: &mut Vector<T>) {
        std::mem::swap(&mut self.data, &mut other.data);
        std::mem::swap(&mut self.fixed, &mut other.fixed);
    }

    /// Maps the vector from a mapper.
    ///
    /// The elements are not copied: the vector points directly into the memory
    /// held by `mapper`. Only if that memory is not aligned for `T` (possible
    /// with `Mapper::open_memory()` on an arbitrary byte slice) are they copied
    /// into an owned buffer.
    ///
    /// The caller must keep the memory behind `mapper` alive for as long as this
    /// vector is used. `LoudsTrie` does so by owning the `Mapper`.
    ///
    /// # Arguments
    ///
    /// * `mapper` - Mapper to read from
    ///
    /// # Errors
    ///
    /// Returns an error if mapping fails.
    pub(crate) fn map(&mut self, mapper: &mut Mapper) -> std::io::Result<()> {
        // Read the total size (u64)
        let total_size: u64 = mapper.map_value()?;

        // Calculate number of elements
        let elem_size = std::mem::size_of::<T>();
        if elem_size == 0 {
            self.fixed = true;
            return Ok(()); // Zero-sized types
        }

        let num_elements = element_count(total_size, elem_size)?;

        // Point into the mapped memory instead of copying it
        let bytes = mapper.map_bytes(num_elements * elem_size)?;
        let ptr = bytes.as_ptr().cast::<T>();
        self.data = if ptr.is_aligned() {
            Storage::Mapped {
                ptr,
                len: num_elements,
            }
        } else {
            // SAFETY: `bytes` holds exactly `num_elements` unaligned elements.
            Storage::Owned(
                (0..num_elements)
                    .map(|i| unsafe { ptr.add(i).read_unaligned() })
                    .collect(),
            )
        };

        // Skip alignment padding
        let padding = ((8 - (total_size % 8)) % 8) as usize;
        if padding > 0 {
            mapper.seek(padding)?;
        }

        self.fixed = true;
        Ok(())
    }

    /// Reads the vector from a reader.
    ///
    /// # Arguments
    ///
    /// * `reader` - Reader to read from
    ///
    /// # Errors
    ///
    /// Returns an error if reading fails.
    pub fn read(&mut self, reader: &mut Reader<'_>) -> std::io::Result<()> {
        // Read the total size (u64)
        let total_size: u64 = reader.read()?;

        // Calculate number of elements
        let elem_size = std::mem::size_of::<T>();
        if elem_size == 0 {
            return Ok(()); // Zero-sized types
        }

        let size = element_count(total_size, elem_size)?;

        // Note: Original C++ allocates `total_size` bytes up front. The header may
        // not match the data that follows, so grow the buffer as data arrives.
        let chunk = (READ_CHUNK_BYTES / elem_size).max(1);
        let mut data: Vec<T> = Vec::new();
        while data.len() < size {
            let start = data.len();
            let n = chunk.min(size - start);
            data.reserve(n);
            #[allow(clippy::uninit_vec)]
            unsafe {
                data.set_len(start + n);
            }
            reader.read_slice(&mut data[start..])?;
        }
        data.shrink_to_fit();
        self.data = Storage::Owned(data);

        // Skip alignment padding
        let padding = ((8 - (total_size % 8)) % 8) as usize;
        if padding > 0 {
            reader.seek(padding)?;
        }

        Ok(())
    }

    /// Writes the vector to a writer.
    ///
    /// Format:
    /// - u64: total_size (size in bytes)
    /// - [T; size]: array elements
    /// - padding: 8-byte alignment padding
    ///
    /// # Arguments
    ///
    /// * `writer` - Writer to write to
    ///
    /// # Errors
    ///
    /// Returns an error if writing fails.
    pub fn write(&self, writer: &mut Writer<'_>) -> std::io::Result<()> {
        // Write total size as u64
        let total = self.total_size() as u64;
        writer.write(&total)?;

        // Write array elements
        if !self.empty() {
            writer.write_slice(self.as_slice())?;
        }

        // Write alignment padding to 8 bytes
        let padding = ((8 - (total % 8)) % 8) as usize;
        if padding > 0 {
            writer.seek(padding)?;
        }

        Ok(())
    }
}

impl<T: Copy> Default for Vector<T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T: Copy> std::ops::Index<usize> for Vector<T> {
    type Output = T;

    #[inline]
    fn index(&self, index: usize) -> &Self::Output {
        &self.as_slice()[index]
    }
}

impl<T: Copy> std::ops::IndexMut<usize> for Vector<T> {
    #[inline]
    fn index_mut(&mut self, index: usize) -> &mut Self::Output {
        assert!(!self.fixed, "Cannot modify fixed vector");
        &mut self.data.owned_mut()[index]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_vector_new() {
        let vec: Vector<i32> = Vector::new();
        assert_eq!(vec.size(), 0);
        assert!(vec.empty());
    }

    #[test]
    fn test_vector_push_pop() {
        let mut vec = Vector::new();
        vec.push_back(1);
        vec.push_back(2);
        vec.push_back(3);

        assert_eq!(vec.size(), 3);
        assert_eq!(vec[0], 1);
        assert_eq!(vec[1], 2);
        assert_eq!(vec[2], 3);

        vec.pop_back();
        assert_eq!(vec.size(), 2);
    }

    #[test]
    fn test_vector_resize() {
        let mut vec = Vector::new();
        vec.resize(5, 42);

        assert_eq!(vec.size(), 5);
        for i in 0..5 {
            assert_eq!(vec[i], 42);
        }
    }

    #[test]
    fn test_vector_fix() {
        let mut vec = Vector::new();
        vec.push_back(1);
        vec.fix();

        assert!(vec.fixed());
    }

    #[test]
    #[should_panic(expected = "Cannot modify fixed vector")]
    fn test_vector_fixed_push() {
        let mut vec = Vector::new();
        vec.fix();
        vec.push_back(1);
    }

    #[test]
    fn test_vector_write_read() {
        // Rust-specific: Test Vector<T> serialization
        use crate::grimoire::io::{Reader, Writer};

        let mut vec = Vector::new();
        vec.push_back(1u32);
        vec.push_back(2u32);
        vec.push_back(3u32);

        // Write to buffer
        let mut writer = Writer::from_vec(Vec::new());
        vec.write(&mut writer).unwrap();

        let data = writer.into_inner().unwrap();

        // Read back
        let mut reader = Reader::from_bytes(&data);
        let mut vec2: Vector<u32> = Vector::new();
        vec2.read(&mut reader).unwrap();

        assert_eq!(vec2.size(), 3);
        assert_eq!(vec2[0], 1);
        assert_eq!(vec2[1], 2);
        assert_eq!(vec2[2], 3);
    }

    #[test]
    fn test_vector_write_read_empty() {
        // Rust-specific: Test empty Vector<T> serialization
        use crate::grimoire::io::{Reader, Writer};

        let vec: Vector<u64> = Vector::new();

        // Write to buffer
        let mut writer = Writer::from_vec(Vec::new());
        vec.write(&mut writer).unwrap();

        let data = writer.into_inner().unwrap();

        // Read back
        let mut reader = Reader::from_bytes(&data);
        let mut vec2: Vector<u64> = Vector::new();
        vec2.read(&mut reader).unwrap();

        assert_eq!(vec2.size(), 0);
        assert!(vec2.empty());
    }

    #[test]
    fn test_vector_size_larger_than_data() {
        // Rust-specific: A size that the data can't satisfy is an error, not a huge allocation
        use crate::grimoire::io::{Mapper, Reader};

        let mut data = (1u64 << 60).to_le_bytes().to_vec();
        data.extend_from_slice(&[0; 16]);

        let mut vec: Vector<u32> = Vector::new();
        assert!(vec.read(&mut Reader::from_bytes(&data)).is_err());

        let data: &'static [u8] = Box::leak(data.into_boxed_slice());
        let mut vec: Vector<u32> = Vector::new();
        assert!(vec.map(&mut Mapper::open_memory(data)).is_err());
    }

    #[test]
    fn test_vector_size_not_multiple_of_element() {
        // Rust-specific: The size must be a multiple of the element size
        use crate::grimoire::io::Reader;

        let mut data = 6u64.to_le_bytes().to_vec();
        data.extend_from_slice(&[0; 8]);
        let mut vec: Vector<u32> = Vector::new();
        let err = vec.read(&mut Reader::from_bytes(&data)).unwrap_err();
        assert_eq!(err.kind(), std::io::ErrorKind::InvalidData);
    }

    #[test]
    fn test_vector_read_multiple_chunks() {
        // Rust-specific: Vectors larger than one read chunk round-trip
        use crate::grimoire::io::{Reader, Writer};

        let n = READ_CHUNK_BYTES / 4 * 2 + 3;
        let mut vec = Vector::new();
        for i in 0..n {
            vec.push_back(i as u32);
        }
        let mut writer = Writer::from_vec(Vec::new());
        vec.write(&mut writer).unwrap();
        let data = writer.into_inner().unwrap();

        let mut vec2: Vector<u32> = Vector::new();
        vec2.read(&mut Reader::from_bytes(&data)).unwrap();
        assert_eq!(vec2.size(), n);
        assert!((0..n).all(|i| vec2[i] == i as u32));
    }

    #[test]
    fn test_vector_write_alignment() {
        // Rust-specific: Test 8-byte alignment padding
        use crate::grimoire::io::Writer;

        let mut vec = Vector::new();
        vec.push_back(1u8);
        vec.push_back(2u8);
        vec.push_back(3u8);

        let mut writer = Writer::from_vec(Vec::new());
        vec.write(&mut writer).unwrap();

        let data = writer.into_inner().unwrap();

        // Format: 8 bytes (u64 total_size) + 3 bytes (data) + 5 bytes (padding) = 16 bytes
        assert_eq!(data.len(), 16);

        // Check total_size field (first 8 bytes = u64)
        let total_size = u64::from_le_bytes([
            data[0], data[1], data[2], data[3], data[4], data[5], data[6], data[7],
        ]);
        assert_eq!(total_size, 3); // 3 bytes total

        // Check data
        assert_eq!(data[8], 1);
        assert_eq!(data[9], 2);
        assert_eq!(data[10], 3);

        // Check padding (should be zeros)
        assert_eq!(data[11], 0);
        assert_eq!(data[12], 0);
        assert_eq!(data[13], 0);
        assert_eq!(data[14], 0);
        assert_eq!(data[15], 0);
    }

    /// Serializes `values` followed by a sentinel, returning 8-byte aligned storage.
    fn serialized_u32s(values: &[u32]) -> Vec<u64> {
        let mut vec = Vector::new();
        for &v in values {
            vec.push_back(v);
        }
        let mut writer = Writer::from_vec(Vec::new());
        vec.write(&mut writer).unwrap();
        writer.write(&0xDEAD_BEEFu64).unwrap();
        writer
            .into_inner()
            .unwrap()
            .chunks_exact(8)
            .map(|c| u64::from_ne_bytes(c.try_into().unwrap()))
            .collect()
    }

    fn leak_bytes(words: Vec<u64>) -> &'static [u8] {
        let words: &'static [u64] = words.leak();
        // SAFETY: any initialized u64 slice can be viewed as bytes.
        unsafe { std::slice::from_raw_parts(words.as_ptr().cast(), std::mem::size_of_val(words)) }
    }

    #[test]
    fn test_vector_map_is_zero_copy() {
        // Rust-specific: map() must reference the mapped memory, not copy it
        let bytes = leak_bytes(serialized_u32s(&[1, 2, 3]));
        let mut mapper = Mapper::open_memory(bytes);
        let mut vec: Vector<u32> = Vector::new();
        vec.map(&mut mapper).unwrap();

        assert_eq!(vec.as_slice(), &[1, 2, 3]);
        assert_eq!(vec.as_slice().as_ptr().cast::<u8>(), bytes[8..].as_ptr());
        assert_eq!(vec.capacity(), 0);
        assert!(vec.fixed());
        // The alignment padding was skipped
        assert_eq!(mapper.map_value::<u64>().unwrap(), 0xDEAD_BEEF);

        vec.clear();
        assert!(vec.empty());
        vec.push_back(9);
        assert_eq!(vec.as_slice(), &[9]);
    }

    #[test]
    fn test_vector_map_unaligned_falls_back_to_copy() {
        // Rust-specific: unaligned memory must be copied, not referenced
        let aligned = leak_bytes(serialized_u32s(&[1, 2, 3]));
        let mut shifted = vec![0u64; aligned.len() / 8 + 1];
        // SAFETY: the buffer is large enough for `aligned` shifted by one byte.
        unsafe {
            std::ptr::copy_nonoverlapping(
                aligned.as_ptr(),
                shifted.as_mut_ptr().cast::<u8>().add(1),
                aligned.len(),
            );
        }
        let bytes = &leak_bytes(shifted)[1..1 + aligned.len()];
        let mut mapper = Mapper::open_memory(bytes);
        let mut vec: Vector<u32> = Vector::new();
        vec.map(&mut mapper).unwrap();

        assert_eq!(vec.as_slice(), &[1, 2, 3]);
        assert_eq!(mapper.map_value::<u64>().unwrap(), 0xDEAD_BEEF);
    }

    #[test]
    fn test_vector_map_truncated() {
        // Rust-specific: a size beyond the end of the data is an error
        for size in [16u64, u64::MAX] {
            let mut mapper = Mapper::open_memory(leak_bytes(vec![size, 0]));
            let mut vec: Vector<u32> = Vector::new();
            assert!(vec.map(&mut mapper).is_err());
        }
    }
}
