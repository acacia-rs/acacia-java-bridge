//! Book and quill and written book: Bedrock's `pages` (`{text, photoname}`), `title` and `author` NBT as Java's
//! `writable_book_content` and `written_book_content`.

use acacia_bot::{proto::nbt::Value, state::ItemStack as BedrockStack};
use azalea_chat::FormattedText;
use azalea_core::filterable::Filterable;
use azalea_inventory::{
    ItemStack,
    components::{WritableBookContent, WrittenBookContent},
};
use azalea_registry::builtin::ItemKind;

fn filterable<T>(raw: T) -> Filterable<T> {
    Filterable { raw, filtered: None }
}

fn text(v: &Value, key: &str) -> Option<String> {
    match v.get(key)? {
        Value::String(s) => Some(s.to_string()),
        _ => None,
    }
}

/// The text of each page.
pub fn pages(bedrock: &BedrockStack) -> Vec<String> {
    match bedrock.nbt.as_ref().and_then(|n| n.value.get("pages")) {
        Some(Value::List(list)) => list.items.iter().map(|page| text(page, "text").unwrap_or_default()).collect(),
        _ => Vec::new(),
    }
}

/// `stack` with the book contents its Bedrock item carries; other items pass through.
pub fn apply(stack: ItemStack, bedrock: &BedrockStack) -> ItemStack {
    match stack.kind() {
        ItemKind::WritableBook => stack.with_component(WritableBookContent { pages: pages(bedrock).into_iter().map(filterable).collect() }),
        ItemKind::WrittenBook => {
            let nbt = bedrock.nbt.as_ref().map(|n| &n.value);
            let generation = match nbt.and_then(|v| v.get("generation")) {
                Some(Value::Int(g)) => *g,
                _ => 0,
            };
            stack.with_component(WrittenBookContent {
                title: filterable(nbt.and_then(|v| text(v, "title")).unwrap_or_default()),
                author: nbt.and_then(|v| text(v, "author")).unwrap_or_default(),
                generation,
                pages: pages(bedrock).iter().map(|p| filterable(FormattedText::from(p.as_str()))).collect(),
                resolved: true,
            })
        }
        _ => stack,
    }
}

#[cfg(test)]
mod tests {
    use acacia_bot::proto::nbt::{List, Nbt};
    use azalea_inventory::ItemStackData;

    use super::*;

    fn book(fields: Vec<(&str, Value)>) -> BedrockStack {
        let fields = fields.into_iter().map(|(k, v)| (k.into(), v)).collect();
        BedrockStack { network_id: 1, count: 1, nbt: Some(Nbt { name: String::new(), value: Value::Compound(fields) }), ..Default::default() }
    }

    fn page(s: &str) -> Value {
        Value::Compound(vec![("photoname".into(), Value::String("".into())), ("text".into(), Value::String(s.into()))])
    }

    #[test]
    fn a_book_and_quill_carries_its_pages() {
        let stack = book(vec![("pages", Value::List(List { tag: 10, items: vec![page("one"), page("two")] }))]);
        let java = apply(ItemStack::Present(ItemStackData::new(ItemKind::WritableBook, 1)), &stack);
        let content = java.get_component::<WritableBookContent>().unwrap();
        let raw: Vec<_> = content.pages.iter().map(|p| p.raw.as_str()).collect();
        assert_eq!(raw, ["one", "two"]);
    }

    #[test]
    fn a_written_book_carries_title_author_and_pages() {
        let stack = book(vec![
            ("pages", Value::List(List { tag: 10, items: vec![page("hello")] })),
            ("title", Value::String("Saga".into())),
            ("author", Value::String("Me".into())),
        ]);
        let java = apply(ItemStack::Present(ItemStackData::new(ItemKind::WrittenBook, 1)), &stack);
        let content = java.get_component::<WrittenBookContent>().unwrap();
        assert_eq!((content.title.raw.as_str(), content.author.as_str(), content.pages.len()), ("Saga", "Me", 1));
    }
}
