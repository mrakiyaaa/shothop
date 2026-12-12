import { render, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import { Markdown, Rich } from "./markdown";

describe("Markdown", () => {
  it("drops a first heading that repeats the release title and shifts the rest", () => {
    render(
      <Markdown
        title="ShotHop 1.0.0"
        markdown={"## ShotHop 1.0.0\n\nIntro\n\n### Fixes\n- one\n#### Details\ntext"}
      />,
    );
    expect(screen.queryByText("ShotHop 1.0.0")).toBeNull();
    expect(screen.getByRole("heading", { level: 3, name: "Fixes" })).toBeInTheDocument();
    expect(screen.getByRole("heading", { level: 4, name: "Details" })).toBeInTheDocument();
    expect(screen.getByRole("listitem")).toHaveTextContent("one");
  });

  it("keeps a first heading that says something else", () => {
    render(<Markdown title="ShotHop 1.0.0" markdown={"# Big news\nBody"} />);
    expect(screen.getByRole("heading", { level: 3, name: "Big news" })).toBeInTheDocument();
  });

  it("renders HTML in notes as text, never as elements", () => {
    const { container } = render(
      <Markdown markdown={'<img src=x onerror="alert(1)"> [x](javascript:alert(1))'} />,
    );
    expect(container.querySelector("img")).toBeNull();
    expect(container.querySelector("a")).toBeNull();
    expect(container).toHaveTextContent('<img src=x onerror="alert(1)"> x');
  });

  it("says so when there are no notes", () => {
    render(<Markdown markdown="" />);
    expect(screen.getByText("No release notes.")).toBeInTheDocument();
  });
});

describe("Rich", () => {
  it("renders bold, code and links", () => {
    const { container } = render(<Rich text="**Bold** `code` [setup](/setup)" />);
    expect(container.querySelector("strong")).toHaveTextContent("Bold");
    expect(container.querySelector("code")).toHaveTextContent("code");
    expect(screen.getByRole("link", { name: "setup" })).toHaveAttribute("href", "/setup");
  });
});
