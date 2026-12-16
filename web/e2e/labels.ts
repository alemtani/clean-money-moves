import { expect, type Page } from "@playwright/test";

// Checks that what a graph draws doesn't cover itself: run in the page, on its SVG.

/** Every label plate (or, without text, step number) lies clear of every box and of every other. */
export async function expectLabelsClear(page: Page) {
  const overlaps = await page.locator(".graph-scroll svg").evaluate((svg) => {
    type R = { left: number; right: number; top: number; bottom: number };
    const meet = (a: R, b: R) =>
      a.left < b.right && a.right > b.left && a.top < b.bottom && a.bottom > b.top;
    const boxes = [...svg.querySelectorAll("g.node rect")].map((r) => r.getBoundingClientRect());
    const plates = [...svg.querySelectorAll(".edge-label")].flatMap((g) => {
      const shape = g.querySelector("rect") ?? g.querySelector(".step circle");
      return shape ? [{ plate: shape.getBoundingClientRect(), text: g.textContent }] : [];
    });
    return plates.flatMap(({ plate, text }, i) => [
      ...(boxes.some((b) => meet(plate, b)) ? [`${text} on a box`] : []),
      ...plates.slice(i + 1).flatMap((o) => (meet(plate, o.plate) ? [`${text} on ${o.text}`] : [])),
    ]);
  });
  expect(overlaps).toEqual([]);
}

/** No badge (NEW, LAUNDERER, CASH-OUT) touches the name in its box or runs off the graph. */
export async function expectBadgesClear(page: Page) {
  const overlaps = await page.locator(".graph-scroll svg").evaluate((svg) => {
    const edge = svg.getBoundingClientRect();
    return [...svg.querySelectorAll("g.node")].flatMap((node) => {
      const badge = node.querySelector(".badge rect")?.getBoundingClientRect();
      const name = node.querySelector(".node-name")?.getBoundingClientRect();
      if (!badge || !name) return [];
      const meet =
        badge.left < name.right &&
        badge.right > name.left &&
        badge.top < name.bottom &&
        badge.bottom > name.top;
      const off = badge.top < edge.top || badge.right > edge.right;
      return meet || off ? [node.getAttribute("aria-label")] : [];
    });
  });
  expect(overlaps).toEqual([]);
}
