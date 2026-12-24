/// Tells one version of a network from another, or a damaged file. It is not a protection against people.
fn hash(file: &[u8]) -> u64 {
    let step = |h: u64, b: &u8| (h ^ *b as u64).wrapping_mul(0x100_0000_01B3);
    file.iter().fold(0xCBF2_9CE4_8422_2325, step)
}
