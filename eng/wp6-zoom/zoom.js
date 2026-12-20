// Loaded only by the offline gate, in a fresh, single-tab browser profile.
self.setTabZoom = async (factor) => {
  const [tab] = await chrome.tabs.query({ active: true, currentWindow: true });
  await chrome.tabs.setZoom(tab.id, factor);
  return chrome.tabs.getZoom(tab.id);
};
