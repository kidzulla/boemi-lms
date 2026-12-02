import "@testing-library/jest-dom/vitest";

// jsdom tidak mengimplementasikan scrollTo; router memanggilnya saat navigasi.
if (typeof window !== "undefined") {
  window.scrollTo = () => undefined;
}
