//! Book and quill and written book: Bedrock's `pages` (`{text, photoname}`), `title` and `author` NBT as Java's
//! `writable_book_content` and `written_book_content`.

use acacia_bot::{proto::nbt::Value, state::ItemStack as BedrockStack};
use acacia_java_proto::{
    item::typed::{WritableBook, WrittenBook},
    text::Component,
    types::Filterable,
};

use super::Stack;
use crate::registry::ItemKind;

fn filterable<T>(raw: T) -> Filterable<T> {
    Filterable { raw, filtered: None }
}

fn string(v: &Value, key: &str) -> Option<String> {
    match v.get(key)? {
        Value::String(s) => Some(s.to_string()),
        _ => None,
    }
}

/// The text of each page.
pub fn pages(bedrock: &BedrockStack) -> Vec<String> {
    match bedrock.nbt.as_ref().and_then(|n| n.value.get("pages")) {
        Some(Value::List(list)) => list.items.iter().map(|page| string(page, "text").unwrap_or_default()).collect(),
        _ => Vec::new(),
    }
}

/// Gives `stack` (a `kind`) the book contents its Bedrock item carries; other items are left alone.
pub fn apply(stack: &mut Stack, kind: ItemKind, bedrock: &BedrockStack) {
    match kind.name() {
        "minecraft:writable_book" => stack.components.set(&WritableBook(pages(bedrock).into_iter().map(filterable).collect())),
        "minecraft:written_book" => {
            let nbt = bedrock.nbt.as_ref().map(|n| &n.value);
            let generation = match nbt.and_then(|v| v.get("generation")) {
                Some(Value::Int(g)) => *g,
                _ => 0,
            };
            stack.components.set(&WrittenBook {
                title: filterable(nbt.and_then(|v| string(v, "title")).unwrap_or_default()),
                author: nbt.and_then(|v| string(v, "author")).unwrap_or_default(),
                generation,
                pages: pages(bedrock).iter().map(|p| filterable(Component::from_legacy(p))).collect(),
                resolved: true,
            });
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use acacia_bot::proto::nbt::{List, Nbt};

    use super::*;

    fn book(fields: Vec<(&str, Value)>) -> BedrockStack {
        let fields = fields.into_iter().map(|(k, v)| (k.into(), v)).collect();
        BedrockStack { network_id: 1, count: 1, nbt: Some(Nbt { name: String::new(), value: Value::Compound(fields) }), ..Default::default() }
    }

    fn page(s: &str) -> Value {
        Value::Compound(vec![("photoname".into(), Value::String("".into())), ("text".into(), Value::String(s.into()))])
    }

    fn with(kind: ItemKind, bedrock: &BedrockStack) -> Stack {
        let mut stack = crate::items::stack(kind, 1);
        apply(&mut stack, kind, bedrock);
        stack
    }

    #[test]
    fn a_book_and_quill_carries_its_pages() {
        let stack = book(vec![("pages", Value::List(List { tag: 10, items: vec![page("one"), page("two")] }))]);
        let content = with(ItemKind::named("writable_book"), &stack).components.get::<WritableBook>().unwrap().unwrap();
        let raw: Vec<_> = content.0.iter().map(|p| p.raw.as_str()).collect();
        assert_eq!(raw, ["one", "two"]);
    }

    #[test]
    fn a_written_book_carries_title_author_and_pages() {
        let stack = book(vec![
            ("pages", Value::List(List { tag: 10, items: vec![page("hello")] })),
            ("title", Value::String("Saga".into())),
            ("author", Value::String("Me".into())),
        ]);
        let content = with(ItemKind::named("written_book"), &stack).components.get::<WrittenBook>().unwrap().unwrap();
        assert_eq!((content.title.raw.as_str(), content.author.as_str(), content.pages.len()), ("Saga", "Me", 1));
    }
}
