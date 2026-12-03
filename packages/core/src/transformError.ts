import { readFileSync } from "fs";
import { isAbsolute } from "path";
import { fileURLToPath } from "url";

/** A 1-based position in `file`. */
export type ErrorLocation = { file: string; line: number; column: number };

const readFileOrUndefined = (filepath: string) => {
  try {
    return readFileSync(filepath, "utf-8");
  } catch {
    return undefined;
  }
};

/** The lines of `code` around `loc`, pointing at it with `message`. */
const codeFrame = (code: string, loc: ErrorLocation, message: string) => {
  const lines = code.split("\n");
  const startLineNr = Math.max(0, loc.line - 3);
  const endLineNr = Math.min(lines.length, loc.line + 2);
  const padding = endLineNr.toString().length;

  let frame = "";
  for (let i = startLineNr; i < endLineNr; i++) {
    const lineNr = i + 1;
    const isErrorLine = lineNr === loc.line;
    frame += `${isErrorLine ? ">" : " "} ${lineNr.toString().padStart(padding)} | ${lines[i]}\n`;
    if (isErrorLine && loc.column > 0) frame += `${" ".repeat(4 + padding + loc.column)}^ ${message}\n`;
  }
  return frame;
};

/**
 * The first stack frame of `stack` in a file, frames in Node's internals (e.g. its module loaders), in the compiler's
 * unmapped evaluation wrapper or in wasm aren't. Frames from the compiler on are the ones evaluating the code.
 */
const fileLocation = (stack: string): ErrorLocation | undefined => {
  for (const line of stack.split("\n")) {
    // `at fn (<location>)` or `at <location>`, messages can span multiple lines
    const frame = /^\s+at (?:.*?\((.+)\)|(.+))$/.exec(line);
    const position = /^(.+):(\d+):(\d+)$/.exec(frame?.[1] ?? frame?.[2] ?? "");
    if (!position) continue;
    // ES modules are located by URL
    const file = position[1].startsWith("file:") ? fileURLToPath(position[1]) : position[1];
    if (file.replaceAll("\\", "/").endsWith("/core/dist/compiler.cjs")) return;
    if (isAbsolute(file)) return { file, line: Number(position[2]), column: Number(position[3]) };
  }
};

/**
 * Locates the error the transform of `filepath` failed with. Errors of evaluated code are the cause of the
 * compiler's error, located at their first stack frame in a file or, without one, in the evaluated file (`filepath`
 * or a dependency). Other errors are located by the compiler, or in `filepath`. The code frame is of `code` for
 * `filepath`, other files are read. `mapLocation` maps a location in the code the compiler transformed to the file's
 * `code`, e.g. for files it transforms a part of.
 */
export const locateTransformError = (
  err: Error,
  filepath: string,
  code: string,
  mapLocation: (loc: ErrorLocation, code: string) => ErrorLocation = (loc) => loc,
): { error: Error; file: string; loc?: ErrorLocation; frame?: string } => {
  const evaluatedFile = (err as { filepath?: string }).filepath;
  const error = err.cause instanceof Error ? err.cause : err;
  // the causes of other compiler errors are thrown by the plugin (e.g. its `loadFile`), their stack isn't the source's
  const loc = error === err || evaluatedFile !== undefined ? fileLocation(error.stack ?? "") : undefined;
  const file = loc?.file ?? evaluatedFile ?? filepath;
  if (!loc) return { error, file };

  const fileCode = file === filepath ? code : readFileOrUndefined(file);
  if (fileCode === undefined) return { error, file, loc };

  const fileLoc = mapLocation(loc, fileCode);
  return { error, file, loc: fileLoc, frame: codeFrame(fileCode, fileLoc, error.message) };
};
