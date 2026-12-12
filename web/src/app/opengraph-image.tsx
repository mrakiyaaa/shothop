import { ImageResponse } from "next/og";
import { brand } from "@/config/brand";

export const alt = `${brand.name}: ${brand.promise}`;
export const size = { width: 1200, height: 630 };
export const contentType = "image/png";

export default function OpengraphImage() {
  const { colors } = brand;
  return new ImageResponse(
    <div
      style={{
        width: "100%",
        height: "100%",
        display: "flex",
        flexDirection: "column",
        justifyContent: "center",
        padding: "80px",
        color: "#ffffff",
        backgroundImage: `linear-gradient(135deg, ${colors.iconFrom}, ${colors.iconTo})`,
      }}
    >
      <div style={{ fontSize: 44, fontWeight: 700, opacity: 0.9 }}>{brand.name}</div>
      <div style={{ marginTop: 24, fontSize: 72, fontWeight: 700, lineHeight: 1.1 }}>
        {brand.promise}
      </div>
      <div style={{ marginTop: 32, fontSize: 32, opacity: 0.9 }}>
        Free and open source for Windows. USB or Wi-Fi. No cloud.
      </div>
    </div>,
    size,
  );
}
