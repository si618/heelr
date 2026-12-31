import { element } from "./gpui-kit.mjs";
import { als } from "./app.mjs";
export const v_flex = () => element("v_flex");
export const h_flex = () => element("h_flex");
export const h_resizable = (id) => element("h_resizable", { id });
export const resizable_panel = () => element("panel");
const made = (kind) => ({ new: (...given) => element(kind, { id: given[0], given }) });
/** A popover draws its content only while it's open. */
export const Popover = { new: (id) => {
  const el = element("Popover", { id });
  el.content = (what) => { if (el.calls.open?.[0]) el.kids.push(what); return el; };
  return el;
} };
export const Input = made("Input");
export const Textarea = made("Textarea");
export const Link = made("Link");
export const Scrollbar = { vertical: (id) => element("Scrollbar", { id }) };
export const TextView = { markdown: (id, text) => element("markdown", { id, text }), html: (id, text) => element("html", { id, text }) };
export function v_virtual_list(id, count, sizes, key, draw) {
  const el = element("v_virtual_list", { id, count, key });
  el.drawn = () => draw({ start: 0, end: count });
  return el;
}
const position = () => ({ offset: () => ({ x: 0, y: 0 }), viewport_size: () => ({ width: 900, height: 600 }), content_size: () => ({ width: 900, height: 0 }), scroll_to_item() {}, scroll_to_bottom() {}, release: () => true });
export const ScrollHandle = { new: position };
export const VirtualListScrollHandle = { new: position };
function state({ value = "" } = {}) {
  const view = als.getStore();
  const on = {};
  const tell = (name, event = {}) => on[name]?.forEach((act) => als.run(view, () => act(event, view.app.context(view, "event"))));
  let text = value;
  const it = {
    on: (name, act) => { (on[name] ??= []).push(act); return it; },
    value: () => text,
    set_value: (next) => { text = next; },
    /** A person types: the app tells the mod. */
    type: (next) => { text = next; tell("change"); },
    press: (event) => tell("submit", event),
    focus: () => { view.focus?.blurred?.(); view.focus = it; tell("focus"); },
    blurred: () => tell("blur"),
    is_focused: () => view.focus === it,
    selected_range: () => ({ start: text.length, end: text.length }),
    set_selected_range() {}, release: () => true,
  };
  return it;
}
export const InputState = { new: state };
export const TextareaState = { new: state };
