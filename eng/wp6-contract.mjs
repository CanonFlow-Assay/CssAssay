import { hasExpectedSource } from "./wp5-receipt-contract.mjs";

export const examples = {
  modern: ["88d0e7762e033141a0240e9e6f6a6b4d6c17315f9b4dc5ca06a0b73034d59ff6", "", "Pass"],
  legacy: ["815977b3d23074a75f954549faa7b662fce4c18c45a189630122b5810a341610", "", "Fail"],
  fallback: ["d0c1b3a5f22f9d73dbff6540cd84a73f0ffd9d56b3b88cd2da41be5d072c1128", "safari=15.4", "Pass"],
  guard: ["e25041561f56a9622721a2f14c33220963994192113aa44e0f02230ba9eae0e9", "safari=15.4", "Inconclusive"],
  invalid: ["4fb1c76dc042ffd1a0a7a1ee5b49bef531ffafcb91fec580ed96385e2ee6f23b", "", "Fail"],
};

export function expectedTarget(target) {
  if (target === "") return { kind: "baselineWidelyAvailable", as_of: "2026-11-14" };
  const [browser, version] = target.split("=");
  const [major, minor = 0] = version.split(".").map(Number);
  return { kind: "browserVersions", versions: { [browser]: [major, minor, 0] } };
}

export function matchesSource(receipt, example, size, digest) {
  return hasExpectedSource(receipt, size, digest)
    && (example === "custom" || examples[example]?.[0] === digest);
}

export function reflowed(view, factor) {
  return Math.abs(view.zoom - factor) < 0.001 && view.dpr === factor
    && view.width === 1280 / factor && view.visualScale === 1
    && view.pageWidth === view.width && view.overflow.length === 0
    && view.columns === (factor === 1 ? 2 : 1);
}

// Computed opaque sRGB colors from the measured page.
function luminance(rgb) {
  const channels = rgb.match(/^rgb\((\d+), (\d+), (\d+)\)$/u);
  if (!channels) return NaN;
  const [r, g, b] = channels.slice(1).map((value) => {
    const c = Number(value) / 255;
    return c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4;
  });
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
}

export function contrast(foreground, background) {
  const a = luminance(foreground);
  const b = luminance(background);
  return (Math.max(a, b) + 0.05) / (Math.min(a, b) + 0.05);
}
