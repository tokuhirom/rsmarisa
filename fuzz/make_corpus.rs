//! Writes small valid dictionaries to start fuzzing from.

use rsmarisa::{Keyset, Trie};

fn main() -> std::io::Result<()> {
    let dir = std::env::args().nth(1).expect("usage: make_corpus DIR");
    std::fs::create_dir_all(&dir)?;

    let words: &[&[u8]] = &[
        b"",
        b"a",
        b"app",
        b"apple",
        b"application",
        b"pineapple",
        b"banana",
        "かな/仮名".as_bytes(),
        "かな漢字/仮名漢字".as_bytes(),
        "漢字/かんじ".as_bytes(),
    ];
    let numbers: Vec<Vec<u8>> = (0..300u32)
        .map(|i| (i * 7919).to_le_bytes().to_vec())
        .collect();
    let numbers: Vec<&[u8]> = numbers.iter().map(Vec::as_slice).collect();
    let keysets = [("empty", &[][..]), ("words", words), ("numbers", &numbers)];

    // Numbers of tries, TAIL modes (text, binary) and node orders (label, weight)
    for (name, keys) in keysets {
        for num_tries in [1, 2, 3, 5] {
            for (tail, order) in [(0x1000, 0x10000), (0x2000, 0x20000)] {
                let mut keyset = Keyset::new();
                for key in keys {
                    keyset.push_back_bytes(key, 1.0)?;
                }
                let mut trie = Trie::new();
                trie.build(&mut keyset, num_tries | tail | order);
                trie.validate()?;

                let path = format!("{dir}/{name}-{num_tries}-{tail:x}");
                trie.save(&path)?;
                let mut input = b"\x03app\0\0\0\0\0\0\0\0\0\0\0\0".to_vec();
                input.extend(std::fs::read(&path)?);
                std::fs::write(&path, input)?;
            }
        }
    }
    Ok(())
}
