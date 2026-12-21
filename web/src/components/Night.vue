<script setup lang="ts">
import { useId } from "vue";
const id = "n" + useId();
const rnd = (i: number) => Math.abs(Math.sin(153.347 * i + 7) * 911) % 1;
</script>
<template>
  <svg
    class="night"
    viewBox="0 0 1100 224"
    preserveAspectRatio="xMaxYMid slice"
    aria-hidden="true"
  >
    <defs>
      <linearGradient :id="id + 's'" x1=".06" y1=".3" x2="1" y2=".52">
        <stop stop-color="#262867" />
        <stop offset=".52" stop-color="#4949a3" />
        <stop offset="1" stop-color="#777ad4" />
      </linearGradient>
      <radialGradient :id="id + 'g'">
        <stop stop-color="#ffe3cc" stop-opacity=".44" />
        <stop offset="1" stop-color="#e5bce9" stop-opacity="0" />
      </radialGradient>
      <linearGradient :id="id + 'l'" x2="0" y2="1">
        <stop stop-color="#b4a4e6" />
        <stop offset="1" stop-color="#6266be" />
      </linearGradient>
      <linearGradient :id="id + 'f'">
        <stop stop-color="#272967" />
        <stop offset=".62" stop-color="#323579" stop-opacity="0" />
      </linearGradient>
      <path
        :id="id + 't'"
        d="M0 0l-9 28 5-2-10 20 7-2-11 24h36L7 44l7 2L4 26l5 2Z"
      />
    </defs>
    <rect width="1100" height="224" :fill="'url(#' + id + 's)'" />
    <ellipse cx="858" cy="143" rx="377" ry="190" :fill="'url(#' + id + 'g)'" />
    <circle
      v-for="i in 96"
      :key="i"
      :cx="240 + rnd(i) * 850"
      :cy="rnd(i + 121) * 146"
      :r="i % 8 === 1 ? 1.5 : 0.85"
      fill="#fff"
      :opacity="0.3 + rnd(i + 9) * 0.6"
    />
    <path
      v-for="a in [
        [686, 54],
        [1004, 32],
        [595, 80],
        [918, 75],
        [800, 26],
      ]"
      :key="a[0]"
      :transform="'translate(' + a.join(' ') + ')'"
      d="M0 -5 1 0 5 1 1 2 0 7 -1 2 -5 1 -1 0Z"
      fill="#fff8e2"
    />
    <circle cx="858" cy="76" r="62" fill="#fff" opacity=".04" />
    <circle cx="858" cy="76" r="48" fill="#fff" opacity=".08" />
    <path d="M873 44a34 34 0 1 0 18 46 33 33 0 0 1-18-46" fill="#fff0cd" />
    <path
      d="M415 140 567 98 618 112 703 84 761 131 812 113 862 139 944 96 983 109 1073 79 1100 91V190H415"
      fill="#6964b4"
    />
    <path
      d="M415 125 558 91 626 123 685 115 773 149 843 158 968 119 1035 77 1100 110V181H415"
      fill="#4d509e"
    />
    <path d="M520 158H1100V224H520Z" :fill="'url(#' + id + 'l)'" />
    <path
      v-for="i in 17"
      :key="i"
      :d="
        'M' +
        (854 - rnd(i) * 38) +
        ' ' +
        (158 + i * 4) +
        'h' +
        (6 + rnd(i) * 48)
      "
      stroke="#ffdfcc"
      :opacity="0.68 - i * 0.031"
      stroke-linecap="round"
      stroke-width="2"
    />
    <path
      d="M0 127 Q450 68 644 140 Q690 160 778 161L702 169 752 175 497 224H0Z"
      fill="#343877"
    />
    <path d="M903 176 Q993 158 1100 98V216L1030 184Z" fill="#373c80" />
    <g fill="#2c316c">
      <use
        v-for="i in 27"
        :key="i"
        :href="'#' + id + 't'"
        :transform="
          'translate(' +
          (982 + i * 5) +
          ',' +
          (161 - i * 2 - rnd(i) * 47) +
          ') scale(' +
          (0.31 + rnd(i) * 0.7) +
          ')'
        "
      />
    </g>
    <path
      d="M0 169 Q450 95 657 187L744 202 797 224H0Z M868 224 Q1035 194 1100 149V224Z"
      fill="#232961"
    />
    <g fill="#232961">
      <use
        v-for="i in 23"
        :key="i"
        :href="'#' + id + 't'"
        :transform="
          'translate(' +
          (462 + i * 8) +
          ',' +
          (90 + i * 4 - rnd(i) * 45) +
          ') scale(' +
          (0.64 + rnd(i) * 0.7) +
          ')'
        "
      />
    </g>
    <rect width="1100" height="224" :fill="'url(#' + id + 'f)'" />
  </svg>
</template>
