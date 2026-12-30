// Shows every polar at the speed under the pointer.
for (const chart of document.querySelectorAll(".chart")) {
  const [low, high, left, right] = chart.dataset.x.split(" ").map(Number);
  const svg = chart.querySelector("svg"), cross = chart.querySelector(".cross"), tip = chart.querySelector(".tip");
  const series = JSON.parse(chart.querySelector("script").textContent);
  const sink = (points, speed) => {
    const i = points.findIndex((p) => p[0] >= speed);
    if (i < 0 || (i === 0 && points[0][0] > speed)) return null;
    if (i === 0) return points[0][1];
    const [a, b] = [points[i - 1], points[i]];
    return a[1] + ((b[1] - a[1]) * (speed - a[0])) / (b[0] - a[0]);
  };
  const leave = () => { cross.style.visibility = "hidden"; tip.style.display = "none"; };
  svg.addEventListener("pointerleave", leave);
  svg.addEventListener("pointermove", (event) => {
    const box = svg.getBoundingClientRect(), scale = svg.viewBox.baseVal.width / box.width;
    const x = (event.clientX - box.left) * scale;
    if (x < left || x > right) return leave();
    const speed = low + ((x - left) / (right - left)) * (high - low);
    cross.setAttribute("transform", `translate(${x} 0)`);
    cross.style.visibility = "visible";
    const lines = series.map((s, i) => [s.name, i, sink(s.points, speed)]).filter((s) => s[2] !== null);
    tip.replaceChildren(`${speed.toFixed(0)} km/h`, ...lines.map(([name, i, s]) => {
      const line = document.createElement("div"), key = document.createElement("i");
      key.className = `s${i}`;
      key.style.cssText = "display:inline-block;width:10px;height:4px;border-radius:2px;margin-right:6px;vertical-align:middle";
      line.append(key, `${s.toFixed(2)} m/s, ${(speed / 3.6 / s).toFixed(1)} to 1: ${name}`);
      return line;
    }));
    tip.style.display = "block";
    const at = x / scale;
    tip.style.left = at < box.width / 2 ? `${at + 14}px` : `${at - tip.offsetWidth - 14}px`;
  });
}
