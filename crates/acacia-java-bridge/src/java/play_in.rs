//! The serverbound container, chat and book packets, decoded by acacia-java-proto in the reader task before azalea sees
//! the frame (see `entity_in.rs`). Chat frames keep their signatures here but only the text is used.

use acacia_java_proto::{
    Error, Wire,
    ids::play::serverbound as id,
    read_varint,
    server::play::containers::{
        ChatAck, ChatCommand, ChatCommandSigned, ChatSessionUpdate, ContainerButtonClick, ContainerClick, ContainerClose, EditBook, RenameItem, SelectTrade,
        SetBeacon, SignedChat,
    },
};

pub enum PlayIn {
    Chat(SignedChat),
    ChatCommand(ChatCommand),
    ChatCommandSigned(ChatCommandSigned),
    ChatSessionUpdate(ChatSessionUpdate),
    ChatAck(ChatAck),
    ContainerClick(ContainerClick),
    ContainerButtonClick(ContainerButtonClick),
    ContainerClose(ContainerClose),
    SelectTrade(SelectTrade),
    SetBeacon(SetBeacon),
    EditBook(EditBook),
    RenameItem(RenameItem),
}

impl PlayIn {
    /// `None` for a frame that is not one of these.
    pub fn decode(frame: &[u8]) -> Option<Result<Self, Error>> {
        let mut body = frame;
        let packet = read_varint(&mut body).ok()?;
        let decoded = match packet {
            id::CHAT => SignedChat::read(&mut body).map(Self::Chat),
            id::CHAT_COMMAND => ChatCommand::read(&mut body).map(Self::ChatCommand),
            id::CHAT_COMMAND_SIGNED => ChatCommandSigned::read(&mut body).map(Self::ChatCommandSigned),
            id::CHAT_SESSION_UPDATE => ChatSessionUpdate::read(&mut body).map(Self::ChatSessionUpdate),
            id::CHAT_ACK => ChatAck::read(&mut body).map(Self::ChatAck),
            id::CONTAINER_CLICK => ContainerClick::read(&mut body).map(Self::ContainerClick),
            id::CONTAINER_BUTTON_CLICK => ContainerButtonClick::read(&mut body).map(Self::ContainerButtonClick),
            id::CONTAINER_CLOSE => ContainerClose::read(&mut body).map(Self::ContainerClose),
            id::SELECT_TRADE => SelectTrade::read(&mut body).map(Self::SelectTrade),
            id::SET_BEACON => SetBeacon::read(&mut body).map(Self::SetBeacon),
            id::EDIT_BOOK => EditBook::read(&mut body).map(Self::EditBook),
            id::RENAME_ITEM => RenameItem::read(&mut body).map(Self::RenameItem),
            _ => return None,
        };
        Some(decoded.and_then(|packet| if body.is_empty() { Ok(packet) } else { Err(Error::Invalid("bytes after the packet")) }))
    }
}

#[cfg(test)]
mod tests;
