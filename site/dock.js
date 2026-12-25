// The dock at the top of the page grows under the pointer, with the same curve as the real one.
const dock = document.getElementById('dock'), icons = [...dock.querySelectorAll('span')];
let size = icons.map(() => 1), goal = [...size], rest = null, frame = 0;
function step() {
  let moving = false;
  icons.forEach((icon, i) => {
    const left = goal[i] - size[i];
    if (Math.abs(left) > .002) { size[i] += left * .28; moving = true; } else size[i] = goal[i];
    icon.style.setProperty('--grow', size[i]);
  });
  frame = moving ? requestAnimationFrame(step) : 0;
}
const go = () => { frame ||= requestAnimationFrame(step); };
dock.onpointermove = e => {
  if (e.pointerType !== 'mouse' || matchMedia('(prefers-reduced-motion: reduce)').matches) return;
  rest ??= icons.map(icon => { const r = icon.getBoundingClientRect(); return r.left + r.width / 2; });
  goal = rest.map(x => 1 + .5 * Math.cos(Math.min(Math.abs(e.clientX - x) / 135, 1) * Math.PI / 2) ** 2);
  go();
};
dock.onpointerleave = () => { goal = icons.map(() => 1); rest = null; go(); };
