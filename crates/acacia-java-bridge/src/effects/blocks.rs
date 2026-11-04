//! Block name → Java sound group (`block.<group>.break`), from the hand table `data/block_sounds.tsv`: rows
//! `exact|prefix|suffix|contains<TAB>text<TAB>group`, first match wins, stone otherwise.

use std::sync::LazyLock;

const DEFAULT_GROUP: &str = "stone";

static RULES: LazyLock<Vec<(&'static str, &'static str, &'static str)>> = LazyLock::new(|| {
    include_str!("../../data/block_sounds.tsv")
        .lines()
        .filter_map(|line| {
            let mut f = line.split('\t');
            Some((f.next()?, f.next()?, f.next()?))
        })
        .collect()
});

/// `name` is a Bedrock block name; most are Java's too.
pub fn group(name: &str) -> &'static str {
    let name = name.strip_prefix("minecraft:").unwrap_or(name);
    RULES
        .iter()
        .find(|(how, text, _)| match *how {
            "exact" => name == *text,
            "prefix" => name.starts_with(text),
            "suffix" => name.ends_with(text),
            _ => name.contains(text),
        })
        .map_or(DEFAULT_GROUP, |(.., group)| group)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_group_has_java_sounds() {
        use azalea_registry::builtin::SoundEvent;
        use std::str::FromStr;
        let bad: Vec<_> = RULES.iter().map(|r| r.2).filter(|g| SoundEvent::from_str(&format!("block.{g}.break")).is_err()).collect();
        assert!(bad.is_empty(), "no Java sounds for {bad:?}");
    }

    #[test]
    fn groups() {
        assert_eq!(group("minecraft:oak_planks"), "wood");
        assert_eq!(group("minecraft:grass_block"), "grass");
        assert_eq!(group("minecraft:dirt"), "gravel");
        assert_eq!(group("minecraft:stone"), "stone");
        assert_eq!(group("minecraft:white_wool"), "wool");
    }
}
