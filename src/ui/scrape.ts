import type { Scrape } from "../lib/api";
export const SCRAPE_FIELDS = ["item", "title", "link", "content", "author", "date", "image"] as const satisfies readonly (keyof Scrape)[];
export const emptyScrape = (): Scrape => ({ item: "", title: "", link: "", content: "", author: "", date: "", image: "" });
