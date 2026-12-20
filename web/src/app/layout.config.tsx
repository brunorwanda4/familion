import type { BaseLayoutProps } from "fumadocs-ui/layouts/shared";
import { REPO_URL, SITE_NAME } from "@/lib/config";

export const baseOptions: BaseLayoutProps = {
  nav: {
    title: (
      <span className="inline-flex items-center gap-2 font-archivo font-bold tracking-tight">
        <img src="/logo.png" alt={SITE_NAME} width={22} height={22} className="rounded-sm" />
        <span>{SITE_NAME}</span>
      </span>
    ),
  },
  links: [
    { text: "Docs", url: "/docs" },
    { text: "Download", url: "/download" },
    { text: "About", url: "/about" },
    { text: "Open App", url: "/app" },
  ],
  githubUrl: REPO_URL,
};
