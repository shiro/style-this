// @ts-nocheck
import { css } from "@style-this/core";
import "virtual:style-this:/entry.tsx.css";
// locals used by styles are hoisted into the evaluated program under generated names,
// `.name` has to be the one written here
export function Card() {
	function accent() {}
	class Box {}
	const arrow = () => 1;
	const anonymous = function() {};
	const Anonymous = class {};
	const named = function inner(): unknown {
		return inner;
	};
	const NamedClass = class Own {};
	const asserted = (() => 1) as () => number;
	const { fallback = () => 1 } = {} as {
		fallback?: () => number;
	};
	const card = "card-6rgl2z";
	function late() {}
	return card;
}
