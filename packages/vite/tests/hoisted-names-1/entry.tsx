import { css } from "@style-this/core";

// locals used by styles are hoisted into the evaluated program under generated names,
// `.name` has to be the one written here
export function Card() {
  function accent() {}
  class Box {}
  const arrow = () => 1;
  const anonymous = function () {};
  const Anonymous = class {};
  const named = function inner(): unknown {
    return inner;
  };
  const NamedClass = class Own {};
  const asserted = (() => 1) as () => number;
  const { fallback = () => 1 } = {} as { fallback?: () => number };

  const card = css`
    --declaration: ${accent.name};
    --class: ${Box.name};
    --arrow: ${arrow.name};
    --anonymous-function: ${anonymous.name};
    --anonymous-class: ${Anonymous.name};
    --named-function: ${named.name};
    --named-class: ${NamedClass.name};
    --asserted: ${asserted.name};
    --default: ${fallback.name};
    --read-before-declaration: ${late.name};
  `;

  function late() {}

  return card;
}
