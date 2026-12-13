import { NextResponse } from "next/server";
import { brand, stableReleaseAssetUrl } from "@/config/brand";

export function GET() {
  return NextResponse.redirect(stableReleaseAssetUrl(brand.downloads.installerAsset), {
    status: 302,
  });
}
