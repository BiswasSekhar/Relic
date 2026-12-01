"use strict";

const status = document.getElementById("copy-status");

for (const block of document.querySelectorAll(".command")) {
  const code = block.querySelector("code");
  const bar = document.createElement("div");
  bar.className = "copy-bar";
  const button = document.createElement("button");
  button.type = "button";
  button.textContent = "Copy";
  button.setAttribute("aria-label", `Copy ${block.dataset.label}`);
  button.addEventListener("click", async () => {
    try {
      await navigator.clipboard.writeText(code.textContent.trim());
      button.textContent = "Copied";
      status.textContent = `${block.dataset.label} copied.`;
    } catch {
      const range = document.createRange();
      range.selectNodeContents(code);
      const selection = window.getSelection();
      selection.removeAllRanges();
      selection.addRange(range);
      button.textContent = "Press Ctrl+C or ⌘C";
      status.textContent = "The command is selected. Press Control C or Command C to copy it.";
    }
    window.setTimeout(() => { button.textContent = "Copy"; }, 3000);
  });
  bar.append(button);
  block.prepend(bar);
}
