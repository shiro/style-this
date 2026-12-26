// @ts-nocheck
import { css } from "@style-this/core";
import * as _styleThisClasses from "virtual:style-this:./entry.tsx.style-this.js";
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
	const card = _styleThisClasses.__styleThis_var_card_2;
	function late() {}
	return card;
}
