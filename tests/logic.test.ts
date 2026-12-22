import assert from "node:assert/strict";
import path from "node:path";
import { test } from "vitest";
import { buildTreemap } from "../src/components/Treemap";
import { formatBytes, normalizeExtension, timeAgo } from "../src/format";
import { rowsToShow, sizeLabel } from "../src/hidden";
import type { ScanNode } from "../src/types";
import { withoutPending } from "../src/usePendingTrash";

const at = (...parts: string[]) => path.join(path.sep, ...parts);

function node(name: string, size: number, kind: ScanNode["kind"] = "file"): ScanNode {
  return { path: at("r", name), name, kind, size, totalChildren: 0, errorCount: 0, isHidden: false, hiddenCount: 0, modifiedAt: null };
}

test("sizes read the way the app shows them", () => {
  assert.deepEqual([0, -5, NaN, 1, 1023, 1024, 1536, 10 * 1024, 150 * 1024 ** 2, 1.5 * 1024 ** 4].map(formatBytes), ["0 B", "0 B", "0 B", "1 B", "1023 B", "1.00 KB", "1.50 KB", "10.0 KB", "150 MB", "1.50 TB"]);
  assert.equal(normalizeExtension(" .EPUB "), "epub");
});

test("treemap tiles fill the box, without overlap, by size", () => {
  const sizes = [500, 300, 100, 60, 30, 10];
  const tiles = buildTreemap(sizes.map((size, index) => node(`${index}`, size)), 0, 0, 1000, 600);
  assert.equal(tiles.length, sizes.length);
  assert.equal(tiles.reduce((sum, tile) => sum + tile.width * tile.height, 0), 600_000);
  for (const tile of tiles) {
    assert.ok(Math.abs(tile.width * tile.height - tile.node.size * 600) < 6000, `${tile.node.size} got ${tile.width * tile.height}`);
    assert.ok(tile.x >= 0 && tile.y >= 0 && tile.x + tile.width <= 1000 && tile.y + tile.height <= 600);
    for (const other of tiles) {
      const apart = tile.x + tile.width <= other.x || other.x + other.width <= tile.x || tile.y + tile.height <= other.y || other.y + other.height <= tile.y;
      assert.ok(tile === other || apart);
    }
  }
  assert.deepEqual(buildTreemap([node("empty", 0)], 0, 0, 100, 100), []);
});

test("items going to Trash come off every folder that holds them", () => {
  const folder = { ...node("r", 100, "directory"), path: at("r"), totalChildren: 3 };
  const children = [node("big", 60, "directory"), node("mid", 30), node("small", 10)];
  const deep = new Map([[at("r", "big", "x"), { size: 55 }]]);
  const shown = withoutPending(deep, folder, children);
  assert.deepEqual([shown.node?.size, shown.node?.totalChildren, shown.children.map((item) => [item.name, item.size])], [45, 3, [["mid", 30], ["small", 10], ["big", 5]]]);
  const direct = withoutPending(new Map([[at("r", "mid"), { size: 30 }], [at("elsewhere"), { size: 999 }]]), folder, children);
  assert.deepEqual([direct.node?.size, direct.node?.totalChildren, direct.children.map((item) => item.name)], [70, 2, ["big", "small"]]);
  assert.equal(withoutPending(new Map(), folder, children).children, children);
});

test("ages count calendar days", () => {
  const now = new Date(2026, 11, 22, 0, 30).getTime();
  const at = (...date: [number, number, number, number]) => timeAgo(new Date(...date).getTime(), now);
  assert.equal(at(2026, 11, 22, 0), "today");
  assert.equal(at(2026, 11, 21, 23), "yesterday");
  assert.equal(at(2026, 11, 19, 12), "3 days ago");
  assert.equal(at(2026, 10, 20, 12), "1 month ago");
  assert.equal(at(2024, 10, 1, 12), "2 years ago");
});

test("folders that lead to protected ones are not cut off, and never read as empty", () => {
  const big = [3, 2, 1].map((size) => node(`big${size}`, size, "directory"));
  const leading = { ...node("Containers", 0, "directory"), hiddenCount: 3 };
  const locked = { ...node("Mail", 0, "directory"), isHidden: true };
  const { rows, hidden } = rowsToShow([...big, leading, locked, node("empty", 0, "directory")], 2);
  assert.deepEqual(rows.map((item) => item.name), ["big3", "big2", "Containers"]);
  assert.deepEqual(hidden, [locked]);
  assert.equal(sizeLabel(leading), "Size unknown");
  assert.equal(sizeLabel({ ...leading, size: 1024 }), "1.00 KB");
});
