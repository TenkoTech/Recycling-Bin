//! Arrange the Recycling Bin list: group deleted items, choose their details and place Restore and Delete.
//! Tenko draws every row from its own records and performs each action. Changing the layout never restores or erases anything.
use serde_json::{json, Value};
use tenko_layout_sdk::bindings;

// Action, short caption and public icon. An empty icon keeps Tenko's glyph.
// Edit the last two values or reorder the layout below. Actions stay local.
const BUTTONS: &[(&str, &str, &str)] = &[
    ("origin", "Sources", "folder"),
    ("recent", "Recent deletions", "history"),
    ("largest", "Item count", "sliders"),
    ("dates", "Dates", "calendar"),
    ("kinds", "File types", "file"),
];

fn tools(layout: &str) -> &'static [&'static str] {
    match layout {
        "latest" => &["recent", "dates", "origin", "largest"],
        "space" => &["largest", "kinds", "origin", "recent", "dates"],
        _ => &["origin", "dates", "recent", "largest", "kinds"],
    }
}

// One list view. Tenko fills every row from its own records and performs each action.
struct View {
    // Top to bottom. "items" and "previous" are required; "total" is optional.
    sections: &'static [&'static str],
    // Deleted items, outermost first: "source", "folder", "day" or "kind", with the actions on those group rows.
    // At most three levels, each key once. These are group keys, not column fields.
    groups: &'static [(&'static str, &'static [&'static str])],
    // Details after the name: field and header. Fields: "deleted", "type", "source", "items", "size", "location".
    // At most six, each field once. Headers: up to 36 characters, starting with a letter or digit.
    columns: &'static [(&'static str, &'static str)],
    // Actions on deleted item rows: "purge" and/or "restore" (restore is required).
    items: &'static [&'static str],
    // Actions on previous file versions (restore is required).
    previous: &'static [&'static str],
    compact: bool,
}

const SOURCES: View = View {
    sections: &["total", "items", "previous"],
    groups: &[("source", &["purge", "restore"]), ("folder", &["purge", "restore"])],
    columns: &[("deleted", "Deleted"), ("type", "Type"), ("source", "Source")],
    items: &["purge", "restore"],
    previous: &["purge", "restore"],
    compact: false,
};

const LATEST: View = View {
    sections: &["items", "previous", "total"],
    groups: &[("day", &["restore"]), ("source", &[])],
    columns: &[("deleted", "Deleted"), ("type", "Type"), ("location", "Location"), ("source", "Source")],
    items: &["purge", "restore"],
    previous: &["purge", "restore"],
    compact: false,
};

const SPACE: View = View {
    sections: &["total", "previous", "items"],
    groups: &[("kind", &[])],
    columns: &[("type", "Type"), ("items", "Items"), ("source", "Source"), ("deleted", "Deleted")],
    items: &["purge", "restore"],
    previous: &["purge", "restore"],
    compact: true,
};

fn view(layout: &str) -> &'static View {
    match layout {
        "latest" => &LATEST,
        "space" => &SPACE,
        _ => &SOURCES,
    }
}

// Row action, short caption and public icon. Empty values keep Tenko's description and glyph.
// A caption adds to Tenko's description. An icon needs a caption: "trash" or "close" for purge, "history" or "refresh" for restore.
const ROW_BUTTONS: &[(&str, &str, &str)] = &[("purge", "", ""), ("restore", "", "")];

// The shortcut row above the list. Tenko binds each action to the matching
// local command and adds its description to the tooltip.
fn toolbar(settings: &Value) -> Result<Vec<Value>, String> {
    let layout = tools(settings["layout"].as_str().unwrap_or_default());
    let first = settings["first"].as_str().filter(|key| BUTTONS.iter().any(|b| b.0 == *key));
    let style = settings["toolbar"].as_str().unwrap_or_default();
    let count = if style == "compact" { 2 } else { BUTTONS.len() };
    let mut nodes = vec![json!({"id":"tools","kind":"row","parent":null,"props":{"wrap":true}})];
    let others = layout.iter().copied().filter(|key| Some(*key) != first);
    for id in first.into_iter().chain(others).take(count) {
        let &(_, caption, icon) = BUTTONS.iter().find(|b| b.0 == id).ok_or("Unknown shortcut")?;
        let mut button = json!({"action":id, "label":id, "size":"compact"});
        if style != "system" {
            button["iconOnly"] = json!(true);
            button["label"] = json!(caption);
            if !icon.is_empty() { button["icon"] = json!(icon); }
        }
        nodes.push(json!({"id":id, "kind":"button", "parent":"tools", "props":button}));
    }
    Ok(nodes)
}

// The action slots of one group or item row. Tenko keeps negative actions on
// the left, so Delete always comes before Restore whatever the order above.
fn slots(nodes: &mut Vec<Value>, row: &str, actions: &[&str]) -> Result<(), String> {
    let known = [("purge", "negative"), ("restore", "affirmative")];
    // A misspelt action fails the render instead of leaving a row without its button.
    if actions.iter().any(|name| !known.iter().any(|slot| slot.0 == *name)) {
        return Err("Unknown row action".into());
    }
    if actions.is_empty() { return Ok(()); }
    let lane = format!("{row}.actions");
    nodes.push(json!({"id":lane, "kind":"actions", "parent":row, "props":{}}));
    for (action, decision) in known {
        if !actions.contains(&action) { continue; }
        let mut button = json!({"action":action, "label":action, "decision":decision});
        let look = ROW_BUTTONS.iter().find(|b| b.0 == action && !b.1.is_empty());
        if let Some(&(_, caption, icon)) = look {
            button["iconOnly"] = json!(true);
            button["label"] = json!(caption);
            if !icon.is_empty() { button["icon"] = json!(icon); }
        }
        nodes.push(json!({"id":format!("{row}.{action}"), "kind":"button", "parent":lane, "props":button}));
    }
    Ok(())
}

// Declare the list after the shortcuts: the detail columns, then each section
// with its group levels and action slots. No record, path or count is sent.
fn declare(nodes: &mut Vec<Value>, view: &View) -> Result<(), String> {
    let density = if view.compact { json!({"token":"compact"}) } else { json!({}) };
    nodes.push(json!({"id":"view", "kind":"column", "parent":null, "props":density}));
    nodes.push(json!({"id":"columns", "kind":"row", "parent":"view", "props":{}}));
    for &(field, header) in view.columns {
        nodes.push(json!({"id":format!("columns.{field}"), "kind":"text", "parent":"columns", "props":{"text":header}}));
    }
    for &section in view.sections {
        if section == "total" {
            nodes.push(json!({"id":"total", "kind":"row", "parent":"view", "props":{}}));
            continue;
        }
        nodes.push(json!({"id":section, "kind":"column", "parent":"view", "props":{}}));
        if section == "items" {
            for &(key, actions) in view.groups {
                let level = format!("items.by-{key}");
                nodes.push(json!({"id":level, "kind":"row", "parent":"items", "props":{}}));
                slots(nodes, &level, actions)?;
            }
        }
        // The item row stays the last child of its section.
        let row = format!("{section}.row");
        nodes.push(json!({"id":row, "kind":"row", "parent":section, "props":{}}));
        slots(nodes, &row, if section == "items" { view.items } else { view.previous })?;
    }
    Ok(())
}

struct Panel;

impl bindings::exports::nucleus::public_widget::widget::Guest for Panel {
    fn init(version: String) -> Result<(), String> {
        if version == "1.0.0" { Ok(()) } else { Err("Unsupported widget interface".into()) }
    }

    fn render(_id: String, props: String) -> Result<String, String> {
        let input: Value = serde_json::from_str(&props).map_err(|_| "Invalid panel settings")?;
        // Older desktops get the original buttons.
        if input["panelToolbarVersion"].as_u64() != Some(1) {
            return tenko_layout_sdk::render(&props, tools);
        }
        let settings = &input["settings"];
        let mut nodes = toolbar(settings)?;
        if input["panelViewVersion"].as_u64().is_some_and(|version| version >= 1) {
            declare(&mut nodes, view(settings["layout"].as_str().unwrap_or_default()))?;
        }
        Ok(json!({"version":4, "nodes":nodes}).to_string())
    }

    fn on_event(_id: String, _event: String) -> Result<Option<String>, String> { Ok(None) }
}

bindings::export!(Panel with_types_in bindings);
