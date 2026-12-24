const preview = document.querySelector('.screen');
const screenshot = preview.querySelector('img');
const features = document.querySelectorAll('.feature');
const demo = document.querySelector('#demo');
const viewer = document.querySelector('#viewer');
const video = viewer.querySelector('video');
const enlarged = viewer.querySelector('img');

for (const feature of features) {
  feature.addEventListener('click', () => {
    for (const item of features) item.setAttribute('aria-pressed', String(item === feature));
    preview.href = feature.dataset.src;
    screenshot.src = feature.dataset.src;
    screenshot.alt = feature.dataset.alt;
    if (preview.getBoundingClientRect().top < 0) preview.scrollIntoView({ block: 'start' });
  });
}

// Keep the original media links usable in browsers without native dialogs.
for (const trigger of [preview, demo]) {
  trigger.addEventListener('click', (event) => {
    if (!viewer.showModal || event.ctrlKey || event.metaKey || event.shiftKey || event.altKey) return;
    event.preventDefault();
    const playing = trigger === demo;
    video.hidden = !playing;
    enlarged.hidden = playing;
    if (playing) {
      video.src = demo.href;
    } else {
      enlarged.src = preview.href;
      enlarged.alt = screenshot.alt;
    }
    viewer.showModal();
    viewer.scrollLeft = 0;
    if (playing)
      video.play().catch(() => {
        /* The native play control stays available. */
      });
  });
}

viewer.addEventListener('close', () => {
  video.pause();
  video.removeAttribute('src');
  video.load();
});
viewer.addEventListener('click', (event) => {
  if (event.target !== viewer) return;
  const box = viewer.getBoundingClientRect();
  if (
    event.clientX < box.left ||
    event.clientX > box.right ||
    event.clientY < box.top ||
    event.clientY > box.bottom
  )
    viewer.close();
});
