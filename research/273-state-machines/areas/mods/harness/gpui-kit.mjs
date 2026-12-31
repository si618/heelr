// Elements that keep what they were given: their children, and the last arguments of each call.
export class View {}
export function element(kind, args = {}) {
  const el = { kind, args, calls: {}, kids: [] };
  const proxy = new Proxy(el, {
    get(target, name) {
      if (name in target) return target[name];
      if (typeof name !== "string" || name === "then") return undefined;
      return (...given) => {
        if (name === "child" || name === "trigger" || name === "content") target.kids.push(given[0]);
        else if (name === "children") target.kids.push(...given[0]);
        else if (name === "when") return given[0] ? given[1](proxy) : proxy;
        else target.calls[name] = given;
        return proxy;
      };
    },
    set(target, name, value) { target[name] = value; return true; },
    has: (target, name) => name in target,
  });
  return proxy;
}
export const div = () => element("div");
export const svg = (path) => element("svg", { path });
export const image = (path) => element("image", { path });
