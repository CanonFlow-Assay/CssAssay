const exits = Object.freeze({ Pass: 0, Fail: 1, Inconclusive: 2, ToolFailure: 3 });

export function exitForVerdict(verdict) {
  return Object.hasOwn(exits, verdict) ? exits[verdict] : null;
}

export function receiptsHaveIdenticalBytes(nativeText, wasmText) {
  return nativeText === `${wasmText}\n`;
}

export function hasExpectedSource(receipt, bytes, sha256) {
  const [source] = receipt.sources;
  return receipt.sources.length === 1 && source.path === "playground.css"
    && source.bytes === bytes && source.sha256 === sha256;
}

export function isCleanMaximumReceipt(receipt, bytes, sha256) {
  return receipt.verdict === "Pass" && receipt.findings.length === 0
    && receipt.missingEvidence.length === 0 && hasExpectedSource(receipt, bytes, sha256);
}

export function maskSourceBudgetReason(receipt) {
  return {
    ...receipt,
    missingEvidence: receipt.missingEvidence.map((gap) => ({ ...gap, reason: "<source-budget>" })),
  };
}
