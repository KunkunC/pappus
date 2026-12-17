<template>
  <svg class="horizon" viewBox="0 0 880 230" preserveAspectRatio="none" aria-hidden="true">
    <defs>
      <linearGradient id="sky" x1=".2" y1=".7" x2="1" y2=".15">
        <stop stop-color="var(--dawn)" />
        <stop offset=".6" stop-color="var(--sky)" />
        <stop offset="1" stop-color="var(--azure)" />
      </linearGradient>
      <linearGradient id="ridge" x1="0" y1="0" x2="1" y2=".3">
        <stop stop-color="var(--dawn)" />
        <stop offset="1" stop-color="var(--mountain)" />
      </linearGradient>
      <radialGradient id="sun">
        <stop stop-color="#fffecd" stop-opacity=".9" />
        <stop offset="1" stop-color="#ffe8ba" stop-opacity="0" />
      </radialGradient>
    </defs>
    <rect width="880" height="230" fill="url(#sky)" />
    <ellipse cx="570" cy="148" rx="200" ry="134" fill="url(#sun)" opacity=".74" />
    <g fill="none" stroke="white" stroke-width="1" opacity=".5">
      <path d="M434 165Q563 2 739 90" stroke-dasharray="3 5" />
      <path d="M565 176Q715 -40 919 94" />
      <circle cx="642" cy="66" r="3" fill="white" />
      <circle cx="828" cy="54" r="3" fill="white" />
    </g>
    <g stroke="#fff" stroke-opacity=".46" stroke-width="1" fill="url(#ridge)">
      <path opacity=".38" d="M220 232Q360 120 459 149T683 126T902 68V235Z" />
      <path opacity=".6" d="M-10 228C232 235 331 126 531 159S769 88 891 113V240H-10Z" />
      <path opacity=".76" d="M-10 238C231 212 269 150 536 190S757 138 890 144V240Z" />
      <path d="M211 242C345 215 413 172 579 206S754 185 891 157V248Z" />
      <path opacity=".6" d="M462 236C535 206 639 249 758 211Q826 185 887 200V240Z" />
    </g>
  </svg>
</template>
<style scoped>
.horizon {
  position: absolute;
  inset: 0;
  width: 100%;
  height: 100%;
  pointer-events: none;
  --dawn: #eff9ff;
  --sky: #b6e2fb;
  --azure: #80b8fc;
  --mountain: #4184e3;
}
:root[data-theme="dark"] .horizon {
  --dawn: #1b304d;
  --sky: #345486;
  --azure: #295392;
  --mountain: #0c2d60;
}
</style>
