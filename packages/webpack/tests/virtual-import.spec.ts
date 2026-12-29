import { describe, it, expect } from "vitest";
import { noopFileImport, noopFileUrl } from "../src/loaders/consts";

describe("noopFileImport", () => {
  it("doesn't depend on the project's location", () => {
    const request = (root: string) =>
      noopFileImport(`${root}/node_modules/@style-this/webpack/style-this.css`, `${root}/src/App.tsx`);

    expect(request("/a")).toBe(request("/b/c"));
    expect(request("/a")).toBe(
      "../node_modules/@style-this/webpack/style-this.css?filepath=..%2F..%2F..%2Fsrc%2FApp.tsx",
    );
  });

  it("prefixes requests into dot-directories with `./`", () => {
    const request = noopFileImport("/a/.yarn/@style-this/webpack/style-this.css", "/a/App.tsx");

    expect(request).toBe("./.yarn/@style-this/webpack/style-this.css?filepath=..%2F..%2F..%2FApp.tsx");
  });

  it("escapes `?` and `#` in the path", () => {
    const request = noopFileImport("/a/#lib?/webpack/style-this.css", "/a/src/App.tsx");

    expect(request).toBe("../\0#lib\0?/webpack/style-this.css?filepath=..%2F..%2Fsrc%2FApp.tsx");
  });
});

describe("noopFileUrl", () => {
  it("is relative to the noop file and keeps the query", () => {
    const url = (url: string) =>
      noopFileUrl("/a/node_modules/@style-this/webpack/style-this.css", url, "/a/src/App.tsx");

    expect(url("./b c.svg?d#e")).toBe("../../../src/b c.svg?d#e");
    expect(url("../b.svg")).toBe("../../../b.svg");
  });

  it("encodes the `%` of folder names, not of the url, if urls are decoded", () => {
    const url = (decoded?: boolean) =>
      noopFileUrl("/a/node_modules/w/style-this.css", "./b%20c.svg", "/a/100%/App.tsx", decoded);

    expect(url()).toBe("../../100%25/b%20c.svg");
    expect(url(false)).toBe("../../100%/b%20c.svg");
  });
});
