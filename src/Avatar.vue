<script setup lang="ts">
import ceramic from "./assets/sol-companion.png";
defineProps<{ avatar: string; name?: string }>();
</script>
<template>
  <span
    class="character-avatar"
    :class="`character-${avatar.startsWith('data:') ? 'custom' : avatar}`"
  >
    <img
      v-if="avatar === 'ceramic' || avatar.startsWith('data:')"
      :src="avatar === 'ceramic' ? ceramic : avatar"
      :alt="name ?? ''"
    />
    <svg v-else viewBox="0 0 96 96" role="img" :aria-label="name ?? avatar">
      <defs>
        <linearGradient id="puff-paint" x2=".8" y2="1">
          <stop stop-color="#ff9fc5" />
          <stop offset="1" stop-color="#eb609c" />
        </linearGradient>
        <linearGradient id="ember-paint" x2=".8" y2="1">
          <stop stop-color="#ffb07d" />
          <stop offset="1" stop-color="#ec6b50" />
        </linearGradient>
        <linearGradient id="mint-paint" x2=".6" y2="1">
          <stop stop-color="#b0df9b" />
          <stop offset="1" stop-color="#65ac88" />
        </linearGradient>
        <linearGradient id="cosmo-paint" x2=".7" y2="1">
          <stop stop-color="#c0b2f4" />
          <stop offset="1" stop-color="#8b80c9" />
        </linearGradient>
        <linearGradient id="pixel-paint" x2=".7" y2="1">
          <stop stop-color="#a8daee" />
          <stop offset="1" stop-color="#67a5cb" />
        </linearGradient>
        <linearGradient id="peach-paint" x2=".7" y2="1">
          <stop stop-color="#ffe3a0" />
          <stop offset="1" stop-color="#eeb87a" />
        </linearGradient>
      </defs>
      <ellipse cx="48" cy="82" rx="27" ry="4" fill="#292921" opacity=".07" />
      <g v-if="avatar === 'puff'">
        <path
          d="M23 38C18 20 39 13 48 27 62 12 82 26 76 42 94 50 81 72 65 70 57 82 43 77 37 70 15 76 5 52 23 38Z"
          fill="url(#puff-paint)"
        />
        <path
          d="m29 70-3 7m34-6 5 7"
          stroke="#cb5288"
          stroke-width="6"
          stroke-linecap="round"
        />
        <path
          d="M30 33q-5 7-4 11"
          stroke="#ffe0ed"
          stroke-width="4"
          stroke-linecap="round"
        />
        <circle cx="39" cy="47" r="3" fill="#573849" />
        <circle cx="62" cy="47" r="3" fill="#573849" />
        <path
          d="M47 55q4 5 8 0"
          fill="none"
          stroke="#573849"
          stroke-width="2.5"
          stroke-linecap="round"
        />
        <ellipse cx="31" cy="55" rx="5" ry="3" fill="#ffb4d2" />
        <ellipse cx="69" cy="55" rx="5" ry="3" fill="#ffb4d2" />
      </g>
      <g v-else-if="avatar === 'ember'">
        <path
          d="M22 62V42a26 26 0 0 1 52 0v20q10 8 5 14-5 5-13-2-7 12-15 2-8 9-16 0-9 8-15 2-5-6 2-16Z"
          fill="url(#ember-paint)"
        />
        <path
          d="M32 34q5-8 12-8"
          stroke="#ffdbc4"
          stroke-width="4"
          fill="none"
          stroke-linecap="round"
        />
        <circle cx="39" cy="47" r="3.5" fill="#693e37" />
        <circle cx="60" cy="47" r="3.5" fill="#693e37" />
        <path
          d="M44 57q5 4 10 0"
          stroke="#693e37"
          stroke-width="2.5"
          fill="none"
          stroke-linecap="round"
        />
        <circle cx="30" cy="55" r="4" fill="#ffb592" />
        <circle cx="69" cy="55" r="4" fill="#ffb592" />
      </g>
      <g v-else-if="avatar === 'mint'">
        <path
          d="M23 40C6 16 35 8 42 28h12C63 8 91 19 74 41 92 75 11 89 18 53Z"
          fill="url(#mint-paint)"
        />
        <ellipse cx="48" cy="63" rx="22" ry="12" fill="#c4e6b3" />
        <circle cx="31" cy="29" r="4.5" fill="#edf5da" />
        <circle cx="66" cy="29" r="4.5" fill="#edf5da" />
        <circle cx="32" cy="30" r="2.5" fill="#3e6657" />
        <circle cx="65" cy="30" r="2.5" fill="#3e6657" />
        <path
          d="M37 49q12 9 24 0"
          stroke="#48735a"
          stroke-width="2.5"
          fill="none"
          stroke-linecap="round"
        />
        <path
          d="m24 72-6 5m53-6 6 5"
          stroke="#669b75"
          stroke-width="6"
          stroke-linecap="round"
        />
      </g>
      <g v-else-if="avatar === 'cosmo'">
        <path
          d="M21 65V40q0-24 27-24 28 0 28 25v33l-12-7-10 9-12-8-11 8-10-6Z"
          fill="url(#cosmo-paint)"
        />
        <path
          d="M32 32q5-7 12-7"
          stroke="#e4dcff"
          stroke-width="4"
          fill="none"
          stroke-linecap="round"
        />
        <circle cx="38" cy="46" r="4" fill="#4d416f" />
        <circle cx="60" cy="46" r="4" fill="#4d416f" />
        <path
          d="M45 58q4 4 8 0"
          stroke="#4d416f"
          stroke-width="2.5"
          fill="none"
          stroke-linecap="round"
        />
        <path d="m78 18 2 6 6 2-6 2-2 6-2-6-6-2 6-2Z" fill="#c7b2ef" />
      </g>
      <g v-else-if="avatar === 'pixel'">
        <path d="M48 17v9" stroke="#73a2b8" stroke-width="4" />
        <circle cx="48" cy="15" r="5" fill="#f1ce86" />
        <rect
          x="17"
          y="28"
          width="63"
          height="46"
          rx="18"
          fill="url(#pixel-paint)"
        />
        <rect x="26" y="39" width="45" height="23" rx="10" fill="#446c84" />
        <rect x="34" y="46" width="5" height="7" rx="2.5" fill="#e5f8ff" />
        <rect x="58" y="46" width="5" height="7" rx="2.5" fill="#e5f8ff" />
        <path
          d="M44 55q4 4 8 0"
          fill="none"
          stroke="#e5f8ff"
          stroke-width="2"
          stroke-linecap="round"
        />
        <path
          d="M12 45v14m72-14v14"
          stroke="#80b7cf"
          stroke-width="7"
          stroke-linecap="round"
        />
        <path
          d="M31 75v4m33-4v4"
          stroke="#70a8c2"
          stroke-width="7"
          stroke-linecap="round"
        />
      </g>
      <g v-else>
        <path
          d="m22 38 2-22 20 14h10l19-14 3 25q14 32-27 35C12 77 10 51 22 38Z"
          fill="url(#peach-paint)"
        />
        <path d="m29 24 10 10-11 2m39-12-10 10 11 2" fill="#e9a5a0" />
        <circle cx="36" cy="48" r="3.5" fill="#725d4d" />
        <circle cx="62" cy="48" r="3.5" fill="#725d4d" />
        <path
          d="m45 55 4 3 4-3m-4 3v4m-9-2q3 5 9 2 6 3 9-2"
          fill="none"
          stroke="#725d4d"
          stroke-width="2"
          stroke-linecap="round"
        />
        <path
          d="m22 53 10 2m-10 5 10-1m36-4 10-2m-10 6 10 1"
          stroke="#ba977b"
          stroke-width="1.5"
          stroke-linecap="round"
        />
      </g>
    </svg>
  </span>
</template>
