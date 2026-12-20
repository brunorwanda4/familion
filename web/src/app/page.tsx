import { HomeLayout } from "fumadocs-ui/layouts/home";
import { baseOptions } from "@/app/layout.config";
import { HomePage } from "@/components/home-page";
import { SiteFooter } from "@/components/site-footer";

export default function RootPage() {
  return (
    <HomeLayout {...baseOptions}>
      <HomePage />
      <SiteFooter />
    </HomeLayout>
  );
}
