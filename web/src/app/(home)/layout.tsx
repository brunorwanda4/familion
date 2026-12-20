import type { ReactNode } from "react";
import { HomeLayout } from "fumadocs-ui/layouts/home";
import { baseOptions } from "@/app/layout.config";
import { SiteFooter } from "@/components/site-footer";

export default function HomeGroupLayout({ children }: { children: ReactNode }) {
  return (
    <HomeLayout {...baseOptions}>
      {children}
      <SiteFooter />
    </HomeLayout>
  );
}
