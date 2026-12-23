import { createApp } from "vue";
import App from "./App.vue";
import CallPill from "./CallPill.vue";
import "./style.css";

// The floating call window loads the same page with this mark.
const floating = location.hash === "#chamada";
if (floating) document.documentElement.classList.add("floating");
createApp(floating ? CallPill : App).mount("#app");
