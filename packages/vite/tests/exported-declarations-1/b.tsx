import { css } from "@style-this/core";

export function getLink() {
  return css`
    text-decoration: ${underline(false)};
    border-bottom: ${border};
    ${focus().css}
  `;
}

// declared below their uses
function underline(enabled: boolean) {
  return enabled ? "underline" : decoration;
}

// its CSS moves up with it
function focus() {
  return css`outline: none;`;
}

const accent = "blue",
  outline = accent;

export class Theme {
  static accent = css`
    color: ${accent};
    outline-color: ${outline};
    text-decoration: ${underline(true)};
  `;
}

const decoration = "none";
// `accent` and `borderStyle` move up with it
const border = `1px ${borderStyle} ${accent}`;
const borderStyle = "solid";
// destructured into a temporary when the importer evaluates it, which doesn't change the class
// names above
export const { weight } = { weight: "bold" };

// compiled to JS with the rest
export namespace Sizes {
  export const gap = "2px";
  // members keep their name, even if the outer one is renamed
  export namespace Inner {
    export const gap = "3px";
  }
  export class Unit {
    static gap = "4px";
  }
  // hoisted with the template, the same objects as the members
  import Nested = Inner;
  import type NestedType = Inner;
  export const members = [Nested, Unit];
  export const card = css`
    gap: ${gap};
    padding: ${Nested.gap};
    margin: ${members[1].gap};
  `;
}

export enum Weight {
  Bold = "bold",
  // a string, without a reverse mapping
  Strong = Bold,
}

// merged, each declaration reads it from the value cache
export function Badge() {
  return "badge";
}
export namespace Badge {
  export const color = "olive";
}

// aliases, like `const`
import Inner = Sizes.Inner;
export import InnerSizes = Sizes.Inner;
import type InnerType = Sizes.Inner;

const grid = css`
  gap: ${Sizes.gap};
  padding: ${Inner.gap};
  font-weight: ${Weight.Bold};
  --weights: ${Object.keys(Weight).join(" ")};
  color: ${Badge.color};
  --same-members: ${Sizes.members[0] === Sizes.Inner && Sizes.members[1] === Sizes.Unit};
`;

// references itself under its local name
export default class Palette {
  static primary = "teal";
  static accent = css`
    color: ${Palette.primary};
  `;
}
