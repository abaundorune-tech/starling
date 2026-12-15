//! Local, opt-in packet verification dialogs. The current editor exposes a
//! byte-exact hex fallback; structured packet and NBT widgets are still WIP.
use super::Game;
use horizon_client::{
    dialog::{Action, AfterAction, Body, Button, Click, Control, Dialog, Input, Kind},
    net::{
        verification_nbt_browser::Browser,
        verification_nbt_fields::{self, Field},
        verification_packet::PacketDocument,
        verification_queue::{HistoryEntry, PendingPacket, Resolution},
        verification_trace,
    },
    text::Text,
};
use horizon_core::nbt::Tag;

// Avoid allocating a giant text widget on the render thread. Larger packets
// can still be sent or rejected unchanged; they are not silently truncated.
const MAX_HEX_EDIT_BYTES: usize = 64 * 1024;

fn hex(bytes: &[u8]) -> String {
    use std::fmt::Write;
    let mut result = String::with_capacity(bytes.len().saturating_mul(3));
    for (i, byte) in bytes.iter().enumerate() {
        if i != 0 {
            result.push(' ');
        }
        write!(result, "{byte:02x}").expect("writing to String cannot fail");
    }
    result
}
fn unhex(text: &str) -> Result<Vec<u8>, &'static str> {
    let mut out = Vec::new();
    for part in text.split_whitespace() {
        if part.len() != 2 || !part.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err("Expected two hex digits per byte");
        }
        out.push(u8::from_str_radix(part, 16).map_err(|_| "Invalid byte")?);
        if out.len() > MAX_HEX_EDIT_BYTES {
            return Err("Packet is too large for the hex editor");
        }
    }
    if out.is_empty() {
        return Err("Packet body cannot be empty");
    }
    Ok(out)
}
fn data(serial: u64, ticket: u64) -> Tag {
    Tag::compound([
        ("session", Tag::String(serial.to_string().as_str().into())),
        ("ticket", Tag::String(ticket.to_string().as_str().into())),
    ])
}
fn action(label: &str, id: &str, serial: u64, ticket: u64, with_inputs: bool) -> Button {
    let payload = Some(data(serial, ticket));
    Button {
        label: Text::literal(label),
        tooltip: None,
        width: 100,
        action: Some(if with_inputs {
            Action::Custom {
                id: id.to_owned(),
                additions: payload,
            }
        } else {
            Action::Static(Click::Custom {
                id: id.to_owned(),
                payload,
            })
        }),
    }
}
fn typed_document(packet: &PendingPacket) -> Option<(PacketDocument, Vec<Field>)> {
    if packet.wire_version.is_some() {
        return None;
    }
    let document = PacketDocument::decode(packet.state, packet.body.clone()).ok()?;
    let click = document.custom_click()?;
    if click.id.chars().count() > 4096 {
        return None;
    }
    let rows = match &click.payload {
        Some(tag) => verification_nbt_fields::fields(tag, 256, 4096).ok()?,
        None => Vec::new(),
    };
    Some((document, rows))
}
/// A small set of common user-authored packets with editable named fields.
/// Signed chat is not rewritten: without the signing key the server would
/// reject a modified message, so it remains available through raw bytes.
fn simple_packet(
    packet: &PendingPacket,
) -> Option<(
    horizon_protocol::packets::play::Serverbound,
    Vec<(String, String)>,
)> {
    use horizon_protocol::{State, buf::Reader, packets::play::Serverbound as S};
    if packet.state != State::Play || packet.wire_version.is_some() {
        return None;
    }
    let mut reader = Reader::new(&packet.body);
    let id = reader.varint().ok()?;
    let decoded = S::decode(id, reader.rest()).ok()?;
    let mut fields = Vec::new();
    let mut add = |label: String, value: String| fields.push((label, value));
    match &decoded {
        S::Chat(chat) if chat.signature.is_none() => add("message".into(), chat.message.clone()),
        S::ChatCommand(cmd) => add("command".into(), cmd.command.clone()),
        S::SignUpdate(sign) => {
            for (i, value) in sign.pos.iter().enumerate() {
                add(format!("pos[{i}]"), value.to_string());
            }
            add("front (true/false)".into(), sign.front.to_string());
            for (i, line) in sign.lines.iter().enumerate() {
                add(format!("lines[{i}]"), line.clone());
            }
        }
        S::EditBook(book) => {
            add("slot".into(), book.slot.to_string());
            add(
                "title present (true/false)".into(),
                book.title.is_some().to_string(),
            );
            add("title".into(), book.title.clone().unwrap_or_default());
            for (i, page) in book.pages.iter().enumerate() {
                add(format!("pages[{i}]"), page.clone());
            }
        }
        _ => return None,
    }
    if fields.iter().any(|(_, v)| v.chars().count() > 4096) {
        return None;
    }
    Some((decoded, fields))
}
fn encode_simple(
    mut packet: horizon_protocol::packets::play::Serverbound,
    values: &[String],
) -> Result<Vec<u8>, String> {
    use horizon_protocol::{buf::Reader, packets::play::Serverbound as S};
    let get = |i: usize| {
        values
            .get(i)
            .cloned()
            .ok_or_else(|| "Missing field".to_owned())
    };
    match &mut packet {
        S::Chat(chat) if chat.signature.is_none() => chat.message = get(0)?,
        S::ChatCommand(cmd) => cmd.command = get(0)?,
        S::SignUpdate(sign) => {
            for i in 0..3 {
                sign.pos[i] = get(i)?.parse().map_err(|_| "Invalid position")?;
            }
            sign.front = get(3)?.parse().map_err(|_| "Expected true or false")?;
            for i in 0..4 {
                sign.lines[i] = get(4 + i)?;
            }
        }
        S::EditBook(book) => {
            book.slot = get(0)?.parse().map_err(|_| "Invalid slot")?;
            let present: bool = get(1)?.parse().map_err(|_| "Expected true or false")?;
            book.title = if present { Some(get(2)?) } else { None };
            for i in 0..book.pages.len() {
                book.pages[i] = get(3 + i)?;
            }
        }
        _ => return Err("Unsupported packet".into()),
    }
    let bytes = packet.try_encode().map_err(|e| e.to_string())?;
    let mut reader = Reader::new(&bytes);
    let id = reader.varint().map_err(|e| e.to_string())?;
    let decoded = S::decode(id, reader.rest()).map_err(|e| e.to_string())?;
    if decoded != packet {
        return Err("Some fields cannot be represented on the wire".into());
    }
    Ok(bytes)
}
/// Offer structural SNBT editing only when its text round-trips exactly; this
/// avoids silently destroying unpaired UTF-16 or noncanonical float bits.
fn structural_text(payload: Option<&Tag>) -> Option<String> {
    let Some(tag) = payload else {
        return Some(String::new());
    };
    let text = horizon_client::snbt::to_snbt(tag);
    if text.chars().count() > MAX_HEX_EDIT_BYTES {
        return None;
    }
    let (decoded, used) = horizon_core::nbt::parse_snbt(&text).ok()?;
    (used == text.len() && &decoded == tag).then_some(text)
}
fn parse_structural_text(text: &str) -> Result<Option<Tag>, String> {
    if text.trim().is_empty() {
        return Ok(None);
    }
    let (tag, used) = horizon_core::nbt::parse_snbt(text).map_err(|e| format!("NBT: {e}"))?;
    if !text[used..].trim().is_empty() {
        return Err("NBT: unexpected trailing text".into());
    }
    if matches!(tag, Tag::End) {
        return Err("NBT: End is not a payload".into());
    }
    Ok(Some(tag))
}
fn field(key: String, label: String, value: String) -> Input {
    let multiline =
        (label.starts_with("pages[") || value.contains('\n')).then_some((None, Some(80)));
    Input {
        key,
        control: Control::Text {
            width: 300,
            label: Text::literal(label),
            label_visible: true,
            // A scalar can use two UTF-16 code units, as EditBox counts them.
            initial: value,
            max_length: 8192,
            multiline,
        },
    }
}
fn dialog(packet: &PendingPacket, serial: u64, editing: bool, error: Option<&str>) -> Dialog {
    let names = match packet.state {
        horizon_protocol::State::Handshake => horizon_protocol::ids::handshake::serverbound::NAMES,
        horizon_protocol::State::Login => horizon_protocol::ids::login::serverbound::NAMES,
        horizon_protocol::State::Configuration => {
            horizon_protocol::ids::configuration::serverbound::NAMES
        }
        horizon_protocol::State::Play => horizon_protocol::ids::play::serverbound::NAMES,
        _ => &[],
    };
    let name = if packet.wire_version.is_some() {
        "legacy wire packet"
    } else {
        usize::try_from(packet.packet_id)
            .ok()
            .and_then(|i| names.get(i))
            .copied()
            .unwrap_or("unknown")
    };
    let mut body = vec![Body::Message {
        contents: Text::literal(format!(
            "{name} · {:?} · {} bytes",
            packet.state,
            packet.body.len()
        )),
        width: 300,
    }];
    if packet.early {
        body.push(Body::Message { contents: Text::literal("Пакет подключения: отказ завершит подключение; изменение служебных данных может нарушить протокол. Сервер может отключить за ожидание."), width: 300 });
    }
    if let Some(error) = error {
        body.push(Body::Message {
            contents: Text::literal(error),
            width: 300,
        });
    }
    let mut inputs = Vec::new();
    let mut typed = false;
    let mut simple = false;
    let mut traced = false;
    if editing {
        if let Some((doc, rows)) = typed_document(packet) {
            typed = true;
            body.push(Body::Message {
                contents: Text::literal("Custom click: fields and NBT leaves"),
                width: 300,
            });
            inputs.push(field(
                "click_id".into(),
                "id".into(),
                doc.custom_click().unwrap().id.clone(),
            ));
            for (i, row) in rows.into_iter().enumerate() {
                inputs.push(field(format!("field_{i}"), row.label, row.original));
            }
            if let Some(text) = structural_text(doc.custom_click().unwrap().payload.as_ref()) {
                body.push(Body::Message { contents: Text::literal("NBT целиком (SNBT): можно добавлять и удалять узлы. За одно действие меняйте либо SNBT, либо отдельные поля."), width: 300 });
                inputs.push(Input {
                    key: "nbt_snbt".into(),
                    control: Control::Text {
                        width: 300,
                        label: Text::literal("NBT (SNBT; пусто = без NBT)"),
                        label_visible: true,
                        initial: text,
                        max_length: MAX_HEX_EDIT_BYTES as i32,
                        multiline: Some((None, Some(130))),
                    },
                });
            }
        } else if let Some((_, fields)) = simple_packet(packet) {
            simple = true;
            body.push(Body::Message {
                contents: Text::literal("Поля пакета"),
                width: 300,
            });
            for (i, (label, value)) in fields.into_iter().enumerate() {
                inputs.push(field(format!("simple_{i}"), label, value));
            }
            if packet.body.len() <= MAX_HEX_EDIT_BYTES {
                body.push(Body::Message { contents: Text::literal("Ниже — остальные поля по схеме и полный пакет. За одно действие меняйте только один из трёх разделов."), width: 300 });
                if let Some(document) =
                    verification_trace::Document::decode(packet.state, packet.body.clone())
                {
                    for (i, row) in document.fields.into_iter().enumerate() {
                        inputs.push(field(format!("trace_{i}"), row.label, row.original));
                    }
                }
                inputs.push(Input {
                    key: "trace_raw".into(),
                    control: Control::Text {
                        width: 300,
                        label: Text::literal("Весь пакет (hex)"),
                        label_visible: true,
                        initial: hex(&packet.body),
                        max_length: (MAX_HEX_EDIT_BYTES * 3) as i32,
                        multiline: Some((None, Some(130))),
                    },
                });
            }
        } else if packet.wire_version.is_none()
            && packet.body.len() <= MAX_HEX_EDIT_BYTES
            && let Some(document) =
                verification_trace::Document::decode(packet.state, packet.body.clone())
        {
            traced = true;
            body.push(Body::Message { contents: Text::literal("Поля по схеме: обычные значения — текстом, неизвестные кодеки — в hex, NBT — в SNBT. Неизменённые байты сохраняются. Полный пакет доступен ниже; меняйте либо поля, либо его целиком."), width: 300 });
            for (i, row) in document.fields.into_iter().enumerate() {
                inputs.push(field(format!("trace_{i}"), row.label, row.original));
            }
            inputs.push(Input {
                key: "trace_raw".into(),
                control: Control::Text {
                    width: 300,
                    label: Text::literal("Весь пакет (hex)"),
                    label_visible: true,
                    initial: hex(&packet.body),
                    max_length: (MAX_HEX_EDIT_BYTES * 3) as i32,
                    multiline: Some((None, Some(130))),
                },
            });
        } else if packet.body.len() <= MAX_HEX_EDIT_BYTES {
            body.push(Body::Message { contents: Text::literal("Raw packet bytes, including packet id. This packet's structured schema is not yet available."), width: 300 });
            inputs.push(Input {
                key: "hex".into(),
                control: Control::Text {
                    width: 300,
                    label: Text::literal("Bytes (hex)"),
                    label_visible: true,
                    initial: hex(&packet.body),
                    max_length: (MAX_HEX_EDIT_BYTES * 3) as i32,
                    multiline: Some((None, Some(130))),
                },
            });
        }
    }
    let actions = if editing && !inputs.is_empty() {
        vec![
            action(
                "Передать",
                if typed {
                    "starling:verification_typed"
                } else if simple {
                    "starling:verification_simple"
                } else if traced {
                    "starling:verification_trace"
                } else {
                    "starling:verification_replace"
                },
                serial,
                packet.ticket,
                true,
            ),
            action(
                "Нет",
                "starling:verification_reject",
                serial,
                packet.ticket,
                false,
            ),
            action(
                "Поменять",
                "starling:verification_prompt",
                serial,
                packet.ticket,
                false,
            ),
        ]
    } else {
        vec![
            action(
                "Передать",
                "starling:verification_send",
                serial,
                packet.ticket,
                false,
            ),
            action(
                "Нет",
                "starling:verification_reject",
                serial,
                packet.ticket,
                false,
            ),
            action(
                "Поменять",
                "starling:verification_edit",
                serial,
                packet.ticket,
                false,
            ),
        ]
    };
    Dialog {
        kind: Kind::MultiAction {
            actions,
            exit: None,
            columns: 3,
        },
        title: Text::literal(if editing {
            "Изменить пакет"
        } else {
            "Проверка пакета"
        }),
        external_title: None,
        can_close_with_escape: false,
        pause: false,
        after_action: AfterAction::Close,
        body,
        inputs,
    }
}
fn submitted_text(payload: Option<&Tag>, key: &str) -> Option<String> {
    match payload?.get(key)? {
        Tag::String(s) => s.to_string().ok(),
        _ => None,
    }
}
fn edit_error_dialog(
    packet: &PendingPacket,
    serial: u64,
    error: &str,
    payload: Option<&Tag>,
) -> Dialog {
    let mut result = dialog(packet, serial, true, Some(error));
    for input in &mut result.inputs {
        if let (Some(value), Control::Text { initial, .. }) =
            (submitted_text(payload, &input.key), &mut input.control)
        {
            *initial = value;
        }
    }
    result
}
fn number(payload: Option<&Tag>, key: &str) -> Option<u64> {
    match payload?.get(key)? {
        Tag::String(s) => s.to_string().ok()?.parse().ok(),
        _ => None,
    }
}
// NBT cursor. Exactly three decision buttons remain visible; the operation
// selector and child index navigate or modify the tree when "Поменять" is used.
const TREE_PAGE: usize = 32;
fn tree_path(text: &str) -> Option<Vec<usize>> {
    if text.is_empty() {
        return Some(Vec::new());
    }
    let path: Vec<_> = text
        .split(',')
        .map(str::parse::<usize>)
        .collect::<Result<_, _>>()
        .ok()?;
    (path.len() <= 512).then_some(path)
}
fn tree_path_text(path: &[usize]) -> String {
    path.iter()
        .map(usize::to_string)
        .collect::<Vec<_>>()
        .join(",")
}
fn tree_action(
    label: &str,
    id: &str,
    serial: u64,
    ticket: u64,
    path: &[usize],
    page: usize,
    nbt_index: usize,
    inputs: bool,
) -> Button {
    let payload = Some(Tag::compound([
        ("session", Tag::String(serial.to_string().as_str().into())),
        ("ticket", Tag::String(ticket.to_string().as_str().into())),
        ("path", Tag::String(tree_path_text(path).as_str().into())),
        ("page", Tag::String(page.to_string().as_str().into())),
        (
            "nbt_index",
            Tag::String(nbt_index.to_string().as_str().into()),
        ),
    ]));
    Button {
        label: Text::literal(label),
        tooltip: None,
        width: 100,
        action: Some(if inputs {
            Action::Custom {
                id: id.into(),
                additions: payload,
            }
        } else {
            Action::Static(Click::Custom {
                id: id.into(),
                payload,
            })
        }),
    }
}
fn tree_dialog(
    packet: &PendingPacket,
    serial: u64,
    indexes: &[usize],
    page: usize,
    nbt_index: usize,
    error: Option<&str>,
) -> Option<Dialog> {
    let browser = Browser::decode_index(
        packet.state,
        packet.draft.as_ref().unwrap_or(&packet.body).clone(),
        nbt_index,
    )?;
    let path = if browser.root().is_some() {
        browser.path(indexes).ok()?
    } else if indexes.is_empty() {
        Vec::new()
    } else {
        return None;
    };
    let count = browser.child_count(&path);
    let pages = count.max(1).div_ceil(TREE_PAGE);
    let page = page.min(pages - 1);
    let mut message = format!(
        "Путь по индексам: [{}] · {}\nСтраница {}/{}.\n",
        tree_path_text(indexes),
        browser.summary(&path),
        page + 1,
        pages
    );
    for child in browser.children(&path, page * TREE_PAGE, TREE_PAGE) {
        message.push_str(&child.chars().take(180).collect::<String>());
        message.push('\n');
    }
    let mut body = vec![
        Body::Message {
            contents: Text::literal(message),
            width: 300,
        },
        Body::Message {
            contents: Text::literal(
                "Выбери действие и нажми «Поменять». Изменённое значение сохраняется в черновик. «Передать» отправляет черновик, «Нет» отменяет пакет.",
            ),
            width: 300,
        },
    ];
    if let Some(error) = error {
        body.push(Body::Message {
            contents: Text::literal(error),
            width: 300,
        });
    }
    let mut inputs = Vec::new();
    if let Some(id) = browser.id() {
        inputs.push(Input {
            key: "tree_id".into(),
            control: Control::Text {
                width: 300,
                label: Text::literal("id"),
                label_visible: true,
                initial: id.to_owned(),
                max_length: 65536,
                multiline: None,
            },
        });
    }
    if let Some((index, count, label)) = browser.nbt_selection() {
        body.push(Body::Message {
            contents: Text::literal(format!("NBT {}/{} · {}", index + 1, count, label)),
            width: 300,
        });
        if count > 1 {
            inputs.push(field(
                "tree_nbt_index".into(),
                format!("Выбрать NBT (0–{})", count - 1),
                index.to_string(),
            ));
        }
    }
    if let Some(scalar) = browser.scalar(&path) {
        inputs.push(Input {
            key: "tree_value".into(),
            control: Control::Text {
                width: 300,
                label: Text::literal("Значение узла"),
                label_visible: true,
                initial: scalar.original,
                max_length: 131072,
                multiline: Some((None, Some(80))),
            },
        });
    }
    if browser.is_container(&path) || browser.root().is_none() {
        inputs.push(field(
            "tree_index".into(),
            "Номер дочернего узла / ключ для добавления".into(),
            String::new(),
        ));
        inputs.push(Input {
            key: "tree_snbt".into(),
            control: Control::Text {
                width: 300,
                label: Text::literal("Новый узел (SNBT)"),
                label_visible: true,
                initial: String::new(),
                max_length: 131072,
                multiline: Some((None, Some(60))),
            },
        });
    }
    let options = [
        ("stay", "Сохранить изменения"),
        ("open", "Открыть узел по номеру"),
        ("up", "На уровень выше"),
        ("prev", "Предыдущая страница"),
        ("next", "Следующая страница"),
        ("add", "Добавить узел из SNBT"),
        ("delete", "Удалить текущий узел"),
        ("select_nbt", "Выбрать NBT по номеру"),
        ("fields", "Поля пакета"),
        ("raw", "Байты пакета"),
    ]
    .into_iter()
    .enumerate()
    .map(|(i, (id, text))| (id.to_owned(), Some(Text::literal(text)), i == 0))
    .collect();
    inputs.push(Input {
        key: "tree_op".into(),
        control: Control::SingleOption {
            width: 300,
            options,
            label: Text::literal("Действие"),
            label_visible: true,
        },
    });
    Some(Dialog {
        kind: Kind::MultiAction {
            actions: vec![
                tree_action(
                    "Передать",
                    "starling:verification_tree_send",
                    serial,
                    packet.ticket,
                    indexes,
                    page,
                    nbt_index,
                    true,
                ),
                tree_action(
                    "Нет",
                    "starling:verification_reject",
                    serial,
                    packet.ticket,
                    indexes,
                    page,
                    nbt_index,
                    false,
                ),
                tree_action(
                    "Поменять",
                    "starling:verification_tree_change",
                    serial,
                    packet.ticket,
                    indexes,
                    page,
                    nbt_index,
                    true,
                ),
            ],
            exit: None,
            columns: 3,
        },
        title: Text::literal("Дерево NBT"),
        external_title: None,
        can_close_with_escape: false,
        pause: false,
        after_action: AfterAction::Close,
        body,
        inputs,
    })
}
fn restore_tree_inputs(dialog: &mut Dialog, payload: Option<&Tag>) {
    for input in &mut dialog.inputs {
        if let Some(value) = submitted_text(payload, &input.key) {
            match &mut input.control {
                Control::Text { initial, .. } => *initial = value,
                Control::SingleOption { options, .. } => {
                    for (id, _, initial) in options {
                        *initial = id == &value;
                    }
                }
                _ => {}
            }
        }
    }
}
// Large opaque packets use bounded fixed-size pages. Edits remain a draft until
// the final send, and rejection always discards both draft and original.
const RAW_PAGE_BYTES: usize = 512;
fn paged_action(
    label: &str,
    id: &str,
    serial: u64,
    ticket: u64,
    page: usize,
    inputs: bool,
) -> Button {
    let payload = Some(Tag::compound([
        ("session", Tag::String(serial.to_string().as_str().into())),
        ("ticket", Tag::String(ticket.to_string().as_str().into())),
        ("page", Tag::String(page.to_string().as_str().into())),
    ]));
    Button {
        label: Text::literal(label),
        tooltip: None,
        width: 100,
        action: Some(if inputs {
            Action::Custom {
                id: id.into(),
                additions: payload,
            }
        } else {
            Action::Static(Click::Custom {
                id: id.into(),
                payload,
            })
        }),
    }
}
fn raw_page_dialog(
    packet: &PendingPacket,
    serial: u64,
    requested: usize,
    error: Option<&str>,
    submitted: Option<&str>,
) -> Dialog {
    let bytes = packet.draft.as_ref().unwrap_or(&packet.body);
    let pages = bytes.len().max(1).div_ceil(RAW_PAGE_BYTES);
    let page = requested.min(pages - 1);
    let start = page * RAW_PAGE_BYTES;
    let end = (start + RAW_PAGE_BYTES).min(bytes.len());
    let text = submitted
        .map(str::to_owned)
        .unwrap_or_else(|| hex(&bytes[start..end]));
    let mut body = vec![Body::Message {
        contents: Text::literal(format!(
            "Страница {}/{} · байты {}–{} из {}. Можно менять байты, но не их количество. «Поменять» сохраняет страницу и открывает следующую.",
            page + 1,
            pages,
            start,
            end,
            bytes.len()
        )),
        width: 300,
    }];
    if let Some(error) = error {
        body.push(Body::Message {
            contents: Text::literal(error),
            width: 300,
        });
    }
    Dialog {
        kind: Kind::MultiAction {
            actions: vec![
                paged_action(
                    "Передать",
                    "starling:verification_paged_send",
                    serial,
                    packet.ticket,
                    page,
                    true,
                ),
                paged_action(
                    "Нет",
                    "starling:verification_reject",
                    serial,
                    packet.ticket,
                    page,
                    false,
                ),
                paged_action(
                    "Поменять",
                    "starling:verification_paged_next",
                    serial,
                    packet.ticket,
                    page,
                    true,
                ),
            ],
            exit: None,
            columns: 3,
        },
        title: Text::literal("Изменить пакет: байты"),
        external_title: None,
        can_close_with_escape: false,
        pause: false,
        after_action: AfterAction::Close,
        body,
        inputs: vec![Input {
            key: "hex".into(),
            control: Control::Text {
                width: 300,
                label: Text::literal("Bytes (hex)"),
                label_visible: true,
                initial: text,
                max_length: (RAW_PAGE_BYTES * 3) as i32,
                multiline: Some((None, Some(130))),
            },
        }],
    }
}
// History is a bounded snapshot, not a way to re-send already transmitted packets.
// Paging keeps even a large retained prefix out of a single render widget.
const HISTORY_PAGE_BYTES: usize = 256;
fn history_action(label: &str, id: &str, serial: u64, sequence: u64, page: u64) -> Button {
    Button {
        label: Text::literal(label),
        tooltip: None,
        width: 300,
        action: Some(Action::Static(Click::Custom {
            id: id.into(),
            payload: Some(Tag::compound([
                ("session", Tag::String(serial.to_string().as_str().into())),
                (
                    "sequence",
                    Tag::String(sequence.to_string().as_str().into()),
                ),
                ("page", Tag::String(page.to_string().as_str().into())),
            ])),
        })),
    }
}
fn history_list(entries: &[HistoryEntry], serial: u64) -> Dialog {
    let mut actions = entries
        .iter()
        .rev()
        .map(|entry| {
            history_action(
                &format!(
                    "#{} · {:?} · id {} · {} B · {:?}{}",
                    entry.sequence,
                    entry.state,
                    entry.packet_id,
                    entry.body_len,
                    entry.disposition,
                    if entry.wire_version.is_some() {
                        " · legacy wire"
                    } else {
                        ""
                    }
                ),
                "starling:verification_history_entry",
                serial,
                entry.sequence,
                0,
            )
        })
        .collect::<Vec<_>>();
    actions.push(history_action(
        "Закрыть",
        "starling:verification_history_close",
        serial,
        0,
        0,
    ));
    Dialog {
        kind: Kind::MultiAction {
            actions,
            exit: None,
            columns: 1,
        },
        title: Text::literal("История пакетов"),
        external_title: None,
        can_close_with_escape: true,
        pause: false,
        after_action: AfterAction::Close,
        body: vec![Body::Message {
            contents: Text::literal(
                "Последние пакеты этой сессии. Данные могут содержать личную информацию; старые записи удаляются по мере заполнения.",
            ),
            width: 300,
        }],
        inputs: vec![],
    }
}
fn history_detail(entry: &HistoryEntry, serial: u64, requested_page: usize) -> Dialog {
    let pages = entry.body_prefix.len().max(1).div_ceil(HISTORY_PAGE_BYTES);
    let page = requested_page.min(pages - 1);
    let start = page * HISTORY_PAGE_BYTES;
    let end = (start + HISTORY_PAGE_BYTES).min(entry.body_prefix.len());
    let mut lines = String::new();
    for (index, chunk) in entry.body_prefix[start..end].chunks(16).enumerate() {
        use std::fmt::Write;
        let _ = writeln!(lines, "{:06x}: {}", start + index * 16, hex(chunk));
    }
    let status = if entry.body_prefix.len() < entry.body_len {
        format!(
            "Сохранено {} из {} байт; остальное не записано.",
            entry.body_prefix.len(),
            entry.body_len
        )
    } else {
        format!("{} байт", entry.body_len)
    };
    Dialog {
        kind: Kind::MultiAction {
            actions: vec![
                history_action(
                    "Назад",
                    "starling:verification_history_entry",
                    serial,
                    entry.sequence,
                    page.saturating_sub(1) as u64,
                ),
                history_action(
                    "Дальше",
                    "starling:verification_history_entry",
                    serial,
                    entry.sequence,
                    (page + 1).min(pages - 1) as u64,
                ),
                history_action(
                    "К списку",
                    "starling:verification_history_list",
                    serial,
                    0,
                    0,
                ),
            ],
            exit: None,
            columns: 1,
        },
        title: Text::literal(format!(
            "Пакет #{} · {}/{}",
            entry.sequence,
            page + 1,
            pages
        )),
        external_title: None,
        can_close_with_escape: true,
        pause: false,
        after_action: AfterAction::Close,
        body: vec![
            Body::Message {
                contents: Text::literal(format!(
                    "{:?} · id {} · {:?} · {} · {:?}",
                    entry.state, entry.packet_id, entry.wire_version, status, entry.disposition
                )),
                width: 300,
            },
            Body::Message {
                contents: Text::literal(lines),
                width: 300,
            },
        ],
        inputs: vec![],
    }
}
impl Game<'_> {
    pub(super) fn show_verification_history(&mut self) {
        let Some(remote) = self.remote.as_ref() else {
            return;
        };
        let Some(control) = remote.session.verification() else {
            return;
        };
        let screen = history_list(&control.history_headers(), remote.session.serial());
        self.show_local_parsed_dialog(screen);
    }

    /// Login waits on its network thread; post-login movement and keepalive can pass.
    pub(super) fn poll_verification_dialog(&mut self) {
        let current = self.remote.as_ref().and_then(|remote| {
            remote
                .session
                .verification()
                .and_then(|v| v.front())
                .map(|packet| (remote.session.serial(), packet))
        });
        self.close_stale_verification_dialog(
            current
                .as_ref()
                .map(|(serial, packet)| (*serial, packet.ticket)),
        );
        if self.dialog_open() {
            return;
        }
        let Some((serial, packet)) = current else {
            return;
        };
        let dialog = dialog(&packet, serial, false, None);
        self.show_local_parsed_dialog(dialog);
    }

    /// Only local dialogs may dispatch these actions (checked by dialogs.rs).
    pub(super) fn verification_dialog_click(&mut self, id: &str, payload: Option<&Tag>) {
        if id.starts_with("starling:verification_history_") {
            let Some(serial) = number(payload, "session") else {
                return;
            };
            let Some(remote) = self
                .remote
                .as_ref()
                .filter(|r| r.session.serial() == serial)
            else {
                return;
            };
            let Some(control) = remote.session.verification() else {
                return;
            };
            match id {
                "starling:verification_history_list" => {
                    let screen = history_list(&control.history_headers(), serial);
                    self.show_local_parsed_dialog(screen);
                }
                "starling:verification_history_entry" => {
                    let Some(sequence) = number(payload, "sequence") else {
                        return;
                    };
                    let page = number(payload, "page")
                        .and_then(|p| usize::try_from(p).ok())
                        .unwrap_or(0);
                    let screen = match control.history_entry(sequence) {
                        Some(entry) => history_detail(&entry, serial, page),
                        None => history_list(&control.history_headers(), serial),
                    };
                    self.show_local_parsed_dialog(screen);
                }
                _ => {}
            }
            return;
        }
        let (Some(serial), Some(ticket)) = (number(payload, "session"), number(payload, "ticket"))
        else {
            return;
        };
        let Some(remote) = self
            .remote
            .as_ref()
            .filter(|r| r.session.serial() == serial)
        else {
            return;
        };
        let Some(mut packet) = remote
            .session
            .verification()
            .and_then(|v| v.front())
            .filter(|p| p.ticket == ticket)
        else {
            return;
        };
        // Structured field dialogs can be opened after editing an NBT tree.
        // Decode and apply against that staged body, not the initial packet.
        if matches!(
            id,
            "starling:verification_typed"
                | "starling:verification_simple"
                | "starling:verification_trace"
                | "starling:verification_replace"
        ) {
            if let Some(draft) = packet.draft.take() {
                packet.body = draft;
            }
        }
        if id == "starling:verification_edit" || id == "starling:verification_prompt" {
            let editing = id.ends_with("_edit");
            if editing
                && packet.wire_version.is_none()
                && let Some(tree) = tree_dialog(&packet, serial, &[], 0, 0, None)
            {
                self.show_local_parsed_dialog(tree);
                return;
            }
            if editing
                && packet.body.len() > MAX_HEX_EDIT_BYTES
                && typed_document(&packet).is_none()
            {
                self.show_local_parsed_dialog(raw_page_dialog(&packet, serial, 0, None, None));
            } else {
                self.show_local_parsed_dialog(dialog(&packet, serial, editing, None));
            }
            return;
        }
        if matches!(
            id,
            "starling:verification_tree_send" | "starling:verification_tree_change"
        ) {
            let indexes = submitted_text(payload, "path")
                .and_then(|p| tree_path(&p))
                .unwrap_or_default();
            let page = number(payload, "page")
                .and_then(|p| usize::try_from(p).ok())
                .unwrap_or(0);
            let nbt_index = number(payload, "nbt_index")
                .and_then(|p| usize::try_from(p).ok())
                .unwrap_or(0);
            let result = (|| -> Result<(Vec<u8>, Vec<usize>, usize, usize, bool, bool), String> {
                let mut browser = Browser::decode_index(
                    packet.state,
                    packet.draft.as_ref().unwrap_or(&packet.body).clone(),
                    nbt_index,
                )
                .ok_or("Invalid packet")?;
                let path = if browser.root().is_some() {
                    browser.path(&indexes)?
                } else if indexes.is_empty() {
                    Vec::new()
                } else {
                    return Err("Invalid NBT path".into());
                };
                if browser.id().is_some() {
                    let click_id = submitted_text(payload, "tree_id").ok_or("Missing id")?;
                    browser.update_id(&click_id);
                }
                if let Some(field) = browser.scalar(&path) {
                    let value = submitted_text(payload, "tree_value").ok_or("Missing value")?;
                    browser.update_scalar(&field, &value)?;
                }
                let mut next_path = indexes.clone();
                let pages = browser.child_count(&path).max(1).div_ceil(TREE_PAGE);
                let mut next_page = page.min(pages - 1);
                let mut raw = false;
                let mut fields = false;
                let mut next_nbt = nbt_index;
                // Navigation commands are applied only by the change button;
                // the send button sends the displayed value and current draft.
                if id == "starling:verification_tree_change" {
                    let op = submitted_text(payload, "tree_op").ok_or("Missing action")?;
                    match op.as_str() {
                        "stay" => {}
                        "open" => {
                            let index: usize = submitted_text(payload, "tree_index")
                                .ok_or("Enter a child index")?
                                .parse()
                                .map_err(|_| "Invalid child index")?;
                            next_path.push(index);
                            browser.path(&next_path)?;
                            next_page = 0;
                        }
                        "up" => {
                            next_path.pop();
                            next_page = 0;
                        }
                        "prev" => next_page = next_page.saturating_sub(1),
                        "next" => next_page = (next_page + 1).min(pages - 1),
                        "add" => {
                            let key = submitted_text(payload, "tree_index")
                                .ok_or("Missing key or index")?;
                            let value =
                                submitted_text(payload, "tree_snbt").ok_or("Missing new node")?;
                            browser.insert(&path, &key, &value)?;
                            next_page = 0;
                        }
                        "delete" => {
                            browser.delete(&path)?;
                            next_path.pop();
                            next_page = 0;
                        }
                        "select_nbt" => {
                            let selected: usize = submitted_text(payload, "tree_nbt_index")
                                .ok_or("Missing NBT index")?
                                .parse()
                                .map_err(|_| "Invalid NBT index")?;
                            let (_, count, _) = browser
                                .nbt_selection()
                                .ok_or("This packet has one NBT root")?;
                            if selected >= count {
                                return Err("Invalid NBT index".into());
                            }
                            next_nbt = selected;
                            next_path.clear();
                            next_page = 0;
                        }
                        "fields" => fields = true,
                        "raw" => raw = true,
                        _ => return Err("Unknown action".into()),
                    }
                }
                Ok((
                    browser.encode()?,
                    next_path,
                    next_page,
                    next_nbt,
                    raw,
                    fields,
                ))
            })();
            match result {
                Err(error) => {
                    if let Some(mut screen) =
                        tree_dialog(&packet, serial, &indexes, page, nbt_index, Some(&error))
                    {
                        restore_tree_inputs(&mut screen, payload);
                        self.show_local_parsed_dialog(screen);
                    }
                }
                Ok((body, next_path, next_page, next_nbt, raw, fields)) => {
                    if let Err(error) = remote
                        .session
                        .verification()
                        .unwrap()
                        .stage_body(ticket, body.clone())
                    {
                        if let Some(mut screen) =
                            tree_dialog(&packet, serial, &indexes, page, nbt_index, Some(error))
                        {
                            restore_tree_inputs(&mut screen, payload);
                            self.show_local_parsed_dialog(screen);
                        }
                        return;
                    }
                    if id == "starling:verification_tree_send" {
                        if let Err(error) = remote
                            .session
                            .resolve_verification(ticket, Resolution::Replace(body))
                        {
                            let updated = remote
                                .session
                                .verification()
                                .and_then(|v| v.front())
                                .unwrap_or(packet);
                            if let Some(screen) = tree_dialog(
                                &updated,
                                serial,
                                &indexes,
                                page,
                                nbt_index,
                                Some(&error),
                            ) {
                                self.show_local_parsed_dialog(screen);
                            }
                        }
                    } else if let Some(updated) = remote
                        .session
                        .verification()
                        .and_then(|v| v.front())
                        .filter(|p| p.ticket == ticket)
                    {
                        if raw {
                            self.show_local_parsed_dialog(raw_page_dialog(
                                &updated, serial, 0, None, None,
                            ));
                        } else if fields {
                            let mut editable = updated;
                            if let Some(draft) = editable.draft.take() {
                                editable.body = draft;
                            }
                            if editable.body.len() > MAX_HEX_EDIT_BYTES
                                && typed_document(&editable).is_none()
                            {
                                self.show_local_parsed_dialog(raw_page_dialog(
                                    &editable, serial, 0, None, None,
                                ));
                            } else {
                                self.show_local_parsed_dialog(dialog(
                                    &editable, serial, true, None,
                                ));
                            }
                        } else if let Some(screen) =
                            tree_dialog(&updated, serial, &next_path, next_page, next_nbt, None)
                        {
                            self.show_local_parsed_dialog(screen);
                        }
                    }
                }
            }
            return;
        }
        if matches!(
            id,
            "starling:verification_paged_send" | "starling:verification_paged_next"
        ) {
            let page = number(payload, "page")
                .and_then(|p| usize::try_from(p).ok())
                .unwrap_or(usize::MAX);
            let submitted = submitted_text(payload, "hex");
            let start = page.checked_mul(RAW_PAGE_BYTES);
            let result = (|| -> Result<Vec<u8>, String> {
                let start = start.ok_or("Invalid page")?;
                let current = packet.draft.as_ref().unwrap_or(&packet.body);
                if start >= current.len() {
                    return Err("Invalid page".into());
                }
                let length = (current.len() - start).min(RAW_PAGE_BYTES);
                let bytes = unhex(submitted.as_deref().ok_or("Missing hex data")?)
                    .map_err(str::to_owned)?;
                if bytes.len() != length {
                    return Err(format!("Expected exactly {length} bytes"));
                }
                remote
                    .session
                    .verification()
                    .unwrap()
                    .stage_page(ticket, start, &bytes)
                    .map_err(str::to_owned)
            })();
            match result {
                Err(error) => self.show_local_parsed_dialog(raw_page_dialog(
                    &packet,
                    serial,
                    page,
                    Some(&error),
                    submitted.as_deref(),
                )),
                Ok(body) if id.ends_with("_next") => {
                    let Some(updated) = remote
                        .session
                        .verification()
                        .and_then(|v| v.front())
                        .filter(|p| p.ticket == ticket)
                    else {
                        return;
                    };
                    let pages = body.len().div_ceil(RAW_PAGE_BYTES);
                    self.show_local_parsed_dialog(raw_page_dialog(
                        &updated,
                        serial,
                        (page + 1) % pages,
                        None,
                        None,
                    ));
                }
                Ok(body) => {
                    if let Err(error) = remote
                        .session
                        .resolve_verification(ticket, Resolution::Replace(body))
                    {
                        let updated = remote
                            .session
                            .verification()
                            .and_then(|v| v.front())
                            .unwrap_or(packet);
                        self.show_local_parsed_dialog(raw_page_dialog(
                            &updated,
                            serial,
                            page,
                            Some(&error),
                            submitted.as_deref(),
                        ));
                    }
                }
            }
            return;
        }
        let choice = match id {
            "starling:verification_send" => Resolution::Send,
            "starling:verification_reject" => Resolution::Reject,
            "starling:verification_replace" => {
                let text = submitted_text(payload, "hex");
                match text.as_deref().ok_or("Missing hex data").and_then(unhex) {
                    Ok(body) => Resolution::Replace(body),
                    Err(error) => {
                        self.show_local_parsed_dialog(edit_error_dialog(
                            &packet, serial, error, payload,
                        ));
                        return;
                    }
                }
            }
            "starling:verification_trace" => {
                let Some(document) =
                    verification_trace::Document::decode(packet.state, packet.body.clone())
                else {
                    return;
                };
                let result = (|| -> Result<Vec<u8>, String> {
                    let mut values = Vec::with_capacity(document.fields.len());
                    for i in 0..document.fields.len() {
                        values.push(
                            submitted_text(payload, &format!("trace_{i}"))
                                .ok_or("Missing field")?,
                        );
                    }
                    let fields_changed = values
                        .iter()
                        .zip(&document.fields)
                        .any(|(value, row)| value != &row.original);
                    let raw = submitted_text(payload, "trace_raw").ok_or("Missing packet bytes")?;
                    let raw_body = unhex(&raw).map_err(str::to_owned)?;
                    if fields_changed && raw_body != packet.body {
                        return Err("Change either packet fields or raw bytes, not both".into());
                    }
                    if raw_body != packet.body {
                        Ok(raw_body)
                    } else {
                        document.encode(&values)
                    }
                })();
                match result {
                    Ok(body) => Resolution::Replace(body),
                    Err(error) => {
                        self.show_local_parsed_dialog(edit_error_dialog(
                            &packet, serial, &error, payload,
                        ));
                        return;
                    }
                }
            }
            "starling:verification_simple" => {
                let Some((decoded, fields)) = simple_packet(&packet) else {
                    return;
                };
                let result = (|| -> Result<Vec<u8>, String> {
                    let mut values = Vec::with_capacity(fields.len());
                    for i in 0..fields.len() {
                        values.push(
                            submitted_text(payload, &format!("simple_{i}"))
                                .ok_or("Missing field")?,
                        );
                    }
                    let simple_changed = values
                        .iter()
                        .zip(&fields)
                        .any(|(value, (_, original))| value != original);
                    let mut trace_changed = false;
                    let mut trace_result = None;
                    let mut raw_body = packet.body.clone();
                    if packet.body.len() <= MAX_HEX_EDIT_BYTES {
                        raw_body = unhex(
                            &submitted_text(payload, "trace_raw").ok_or("Missing packet bytes")?,
                        )
                        .map_err(str::to_owned)?;
                        if let Some(document) =
                            verification_trace::Document::decode(packet.state, packet.body.clone())
                        {
                            let mut trace_values = Vec::with_capacity(document.fields.len());
                            for i in 0..document.fields.len() {
                                trace_values.push(
                                    submitted_text(payload, &format!("trace_{i}"))
                                        .ok_or("Missing field")?,
                                );
                            }
                            trace_changed = trace_values
                                .iter()
                                .zip(&document.fields)
                                .any(|(value, row)| value != &row.original);
                            if trace_changed {
                                trace_result = Some(document.encode(&trace_values)?);
                            }
                        }
                    }
                    let raw_changed = raw_body != packet.body;
                    if usize::from(simple_changed)
                        + usize::from(trace_changed)
                        + usize::from(raw_changed)
                        > 1
                    {
                        return Err("Change only one section at a time".into());
                    }
                    if simple_changed {
                        encode_simple(decoded, &values)
                    } else if let Some(body) = trace_result {
                        Ok(body)
                    } else {
                        Ok(raw_body)
                    }
                })();
                match result {
                    Ok(body) => Resolution::Replace(body),
                    Err(error) => {
                        self.show_local_parsed_dialog(edit_error_dialog(
                            &packet, serial, &error, payload,
                        ));
                        return;
                    }
                }
            }
            "starling:verification_typed" => {
                let Some((mut document, rows)) = typed_document(&packet) else {
                    return;
                };
                let updated = (|| -> Result<Vec<u8>, String> {
                    let id = submitted_text(payload, "click_id").ok_or("Missing id")?;
                    let fields_unchanged = rows.iter().enumerate().all(|(i, row)| {
                        submitted_text(payload, &format!("field_{i}")).as_deref()
                            == Some(row.original.as_str())
                    });
                    let old_snbt = structural_text(
                        document
                            .custom_click()
                            .ok_or("Missing packet schema")?
                            .payload
                            .as_ref(),
                    );
                    let new_snbt = old_snbt
                        .as_ref()
                        .map(|_| submitted_text(payload, "nbt_snbt").ok_or("Missing NBT text"))
                        .transpose()?;
                    let structural_changed = old_snbt != new_snbt;
                    if structural_changed && !fields_unchanged {
                        return Err(
                            "Change either SNBT or individual fields, not both at once".into()
                        );
                    }
                    if fields_unchanged
                        && !structural_changed
                        && document.custom_click().is_some_and(|click| click.id == id)
                    {
                        return document.encode().map_err(|e| e.to_string());
                    }
                    let click = document.custom_click_mut().ok_or("Missing packet schema")?;
                    click.id = id;
                    if structural_changed {
                        click.payload =
                            parse_structural_text(new_snbt.as_deref().ok_or("Missing NBT text")?)?;
                    } else if let Some(root) = click.payload.as_mut() {
                        for (i, row) in rows.iter().enumerate() {
                            let value = submitted_text(payload, &format!("field_{i}"))
                                .ok_or("Missing NBT field")?;
                            verification_nbt_fields::apply(root, row, &value)
                                .map_err(|e| format!("{}: {e}", row.label))?;
                        }
                    }
                    document.encode().map_err(|e| e.to_string())
                })();
                match updated {
                    Ok(body) => Resolution::Replace(body),
                    Err(error) => {
                        self.show_local_parsed_dialog(edit_error_dialog(
                            &packet, serial, &error, payload,
                        ));
                        return;
                    }
                }
            }
            _ => return,
        };
        if let Err(error) = remote.session.resolve_verification(ticket, choice) {
            let editing = matches!(
                id,
                "starling:verification_typed"
                    | "starling:verification_simple"
                    | "starling:verification_trace"
                    | "starling:verification_replace"
            );
            let screen = if editing {
                edit_error_dialog(&packet, serial, &error, payload)
            } else {
                dialog(&packet, serial, false, Some(&error))
            };
            self.show_local_parsed_dialog(screen);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn tree_dialog_is_bounded_and_has_three_decisions_even_for_large_lists() {
        use horizon_protocol::{
            State,
            packets::{configuration, play},
        };
        let body = play::Serverbound::CustomClickAction(configuration::CustomClickAction {
            id: "example:click".into(),
            payload: Some(Tag::List((0..600).map(Tag::Int).collect())),
        })
        .encode();
        let packet = PendingPacket {
            ticket: 7,
            generation: 1,
            state: State::Play,
            packet_id: 0,
            wire_version: None,
            early: false,
            prepared: false,
            body,
            draft: None,
        };
        let dialog = tree_dialog(&packet, 5, &[], 0, 0, None).unwrap();
        assert_eq!(dialog.buttons().len(), 3);
        assert!(dialog.body.len() < 5);
        assert!(tree_path("1,2,3").is_some());
        assert!(tree_path("1,no").is_none());
        assert!(tree_dialog(&packet, 5, &[599], 0, 0, None).is_some());
        assert!(tree_dialog(&packet, 5, &[600], 0, 0, None).is_none());
    }

    #[test]
    fn traced_item_nbt_dialog_selects_multiple_roots() {
        use horizon_protocol::{
            State,
            item::{Component, Stack, component},
            packets::play,
        };
        let mut item = Stack::new(42, 1);
        item.added.push((
            component::CUSTOM_DATA,
            Component::Nbt(Tag::compound([("x", Tag::Int(1))])),
        ));
        item.added.push((
            component::CUSTOM_NAME,
            Component::Text(Tag::String("name".into())),
        ));
        let body = play::Serverbound::SetCreativeModeSlot(play::SetCreativeModeSlot {
            slot: 7,
            item: Some(item),
        })
        .encode();
        let packet = PendingPacket {
            ticket: 7,
            generation: 1,
            state: State::Play,
            packet_id: 0,
            wire_version: None,
            early: false,
            prepared: false,
            body,
            draft: None,
        };
        let dialog = tree_dialog(&packet, 5, &[], 0, 0, None).unwrap();
        assert!(
            dialog
                .inputs
                .iter()
                .any(|input| input.key == "tree_nbt_index")
        );
        assert!(!dialog.inputs.iter().any(|input| input.key == "tree_id"));
        assert!(tree_dialog(&packet, 5, &[], 0, 1, None).is_some());
        assert!(tree_dialog(&packet, 5, &[], 0, 2, None).is_none());
    }

    #[test]
    fn named_sign_and_book_fields_roundtrip_and_check_ranges() {
        use horizon_protocol::{
            buf::Reader,
            packets::play::{self, Serverbound as S},
        };
        let sign = S::SignUpdate(play::SignUpdate {
            pos: [1, 64, -3],
            front: true,
            lines: ["a".into(), "b".into(), "c".into(), "d".into()],
        });
        let values = ["1", "64", "-3", "false", "new", "b", "c", "d"].map(str::to_owned);
        let bytes = encode_simple(sign.clone(), &values).unwrap();
        let mut r = Reader::new(&bytes);
        let id = r.varint().unwrap();
        let S::SignUpdate(decoded) = S::decode(id, r.rest()).unwrap() else {
            panic!("sign")
        };
        assert!(!decoded.front);
        assert_eq!(decoded.lines[0], "new");
        let mut bad = values.clone();
        bad[0] = i32::MAX.to_string();
        assert!(encode_simple(sign, &bad).is_err());
        let book = S::EditBook(play::EditBook {
            slot: 0,
            pages: vec!["one".into()],
            title: None,
        });
        let values = ["40", "true", "Title", "page"].map(str::to_owned);
        let bytes = encode_simple(book, &values).unwrap();
        let mut r = Reader::new(&bytes);
        let id = r.varint().unwrap();
        let S::EditBook(decoded) = S::decode(id, r.rest()).unwrap() else {
            panic!("book")
        };
        assert_eq!(decoded.title.as_deref(), Some("Title"));
        assert_eq!(decoded.pages, vec!["page"]);
    }

    #[test]
    fn structural_nbt_editor_refuses_lossy_roundtrips_and_trailing_text() {
        let root = Tag::compound([("list", Tag::List(vec![Tag::Int(1)]))]);
        let text = structural_text(Some(&root)).unwrap();
        assert_eq!(parse_structural_text(&text).unwrap(), Some(root));
        assert_eq!(parse_structural_text("  ").unwrap(), None);
        assert!(parse_structural_text("{a:1} garbage").is_err());
        let odd = Tag::String(horizon_core::nbt::JavaString(vec![0xd800]));
        assert!(structural_text(Some(&odd)).is_none());
    }

    #[test]
    fn hex_editor_never_accepts_invalid_or_empty_bodies() {
        assert_eq!(unhex(&hex(&[0, 10, 255])).unwrap(), vec![0, 10, 255]);
        assert!(unhex("").is_err());
        assert!(unhex("0").is_err());
        assert!(unhex("zz").is_err());
    }
}
