import { expect, it } from "vitest";
import { parsePorts } from "./ports";

it("reads ports and ranges", () => {
  expect(parsePorts("22, 80,8000-8100,")).toEqual([[22, 22], [80, 80], [8000, 8100]]);
  expect(parsePorts("22 80  8000 - 8100")).toEqual([[22, 22], [80, 80], [8000, 8100]]);
});

it("rejects anything else", () => {
  for (const bad of ["", " , ", "0", "65536", "90-80", "http", "1-2-3", "-5", "80-"]) {
    expect(parsePorts(bad), bad).toBeNull();
  }
});
