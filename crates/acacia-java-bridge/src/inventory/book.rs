//! Java's edit-book packet as Bedrock's `BookEdit`s: the pages differing from the held book and quill are replaced,
//! extra ones deleted, and a title signs it.

use acacia_bot::{
    Bot,
    books::{MAX_PAGE_CHARS, MAX_TITLE_CHARS, PageEdit},
};
use azalea_protocol::packets::game::s_edit_book::ServerboundEditBook;

fn clipped(text: &str, max: usize) -> String {
    text.chars().take(max).collect()
}

/// The edits that make the book `want`: every page replaced (appending is a replace past the end; BDS answers
/// opening a book with a resync, so what acacia holds of the old pages can be stale), then surplus pages deleted
/// from the back.
fn edits(have: &[String], want: &[String]) -> Vec<PageEdit> {
    let replaced = want.iter().enumerate().map(|(i, text)| PageEdit::Replace { page: i as u8, text: text.clone() });
    let deleted = (want.len()..have.len()).rev().map(|i| PageEdit::Delete { page: i as u8 });
    replaced.chain(deleted).collect()
}

/// The client's finished edit of the held book and quill. A book Bedrock holds as something else is left alone.
pub fn edit(bot: &mut Bot, p: &ServerboundEditBook) {
    let Some((have, true)) = bot.held_book_pages() else {
        tracing::debug!("edit-book while not holding a book and quill");
        return;
    };
    if have.is_empty() {
        // BDS ignores page edits of a book the player has not opened
        bot.open_held_book();
    }
    let want: Vec<String> = p.pages.iter().map(|page| clipped(page, MAX_PAGE_CHARS)).collect();
    for edit in edits(&have, &want) {
        if let Err(e) = bot.edit_book(&edit) {
            tracing::debug!(error = %e, "book page edit");
        }
    }
    if let Some(title) = &p.title
        && let Err(e) = bot.sign_typed_book(&clipped(title, MAX_TITLE_CHARS))
    {
        tracing::debug!(error = %e, "book signing");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pages(p: &[&str]) -> Vec<String> {
        p.iter().map(|s| (*s).to_owned()).collect()
    }

    #[test]
    fn every_page_is_replaced_and_new_ones_appended() {
        let e = edits(&pages(&["a", "b"]), &pages(&["a", "B", "c"]));
        let replace = |page, text: &str| PageEdit::Replace { page, text: text.into() };
        assert_eq!(e, vec![replace(0, "a"), replace(1, "B"), replace(2, "c")]);
    }

    #[test]
    fn surplus_pages_are_deleted_from_the_back() {
        let e = edits(&pages(&["a", "b", "c"]), &pages(&["a"]));
        assert_eq!(e[1..], [PageEdit::Delete { page: 2 }, PageEdit::Delete { page: 1 }]);
    }
}
