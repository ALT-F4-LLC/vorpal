import { describe, expect, test } from "bun:test";
import {
  Artifact,
  ArtifactStep,
  ArtifactSystem,
  UserEnvironment,
  normalizeSystems,
} from "../index.js";
import type { ArtifactSystemInput } from "../index.js";
import type { Artifact as ArtifactMsg } from "../api/artifact/artifact.js";
import type { ConfigContext } from "../context.js";

function captureArtifactContext(artifacts: ArtifactMsg[]): ConfigContext {
  return {
    getSystem: () => ArtifactSystem.X8664_LINUX,
    addArtifact: async (artifact: ArtifactMsg) => {
      artifacts.push(artifact);
      return "digest";
    },
  } as unknown as ConfigContext;
}

describe("normalizeSystems", () => {
  test("accepts canonical strings and enum values while preserving order", () => {
    const systems: ArtifactSystemInput[] = [
      "x86_64-linux",
      ArtifactSystem.AARCH64_DARWIN,
      "aarch64-linux",
    ];

    expect(normalizeSystems(systems)).toEqual([
      ArtifactSystem.X8664_LINUX,
      ArtifactSystem.AARCH64_DARWIN,
      ArtifactSystem.AARCH64_LINUX,
    ]);
  });

  test("rejects unsupported strings", () => {
    expect(() => normalizeSystems(["riscv64-linux"])).toThrow(
      "unsupported system: riscv64-linux",
    );
  });

  test("rejects UNKNOWN_SYSTEM", () => {
    expect(() => normalizeSystems([ArtifactSystem.UNKNOWN_SYSTEM])).toThrow(
      "unsupported system: UNKNOWN_SYSTEM",
    );
  });
});

describe("Artifact system inputs", () => {
  test("serializes normalized protobuf enum systems", async () => {
    const artifacts: ArtifactMsg[] = [];
    const step = new ArtifactStep("bash").build();

    const digest = await new Artifact(
      "example",
      [step],
      ["x86_64-linux", ArtifactSystem.AARCH64_DARWIN],
    ).build(captureArtifactContext(artifacts));

    expect(digest).toBe("digest");
    expect(artifacts[0]?.systems).toEqual([
      ArtifactSystem.X8664_LINUX,
      ArtifactSystem.AARCH64_DARWIN,
    ]);
  });

  test("raises constructor normalization failures from build", async () => {
    const step = new ArtifactStep("bash").build();
    const artifact = new Artifact("example", [step], ["riscv64-linux"]);

    let error: Error | undefined;
    try {
      await artifact.build({} as ConfigContext);
    } catch (caught) {
      error = caught instanceof Error ? caught : new Error(String(caught));
    }

    expect(error?.message).toBe("unsupported system: riscv64-linux");
  });
});

describe("UserEnvironment symlink activation", () => {
  test("creates the target parent before linking", async () => {
    const artifacts: ArtifactMsg[] = [];
    await new UserEnvironment("user", ["x86_64-linux"])
      .withSymlinks([["/src/a", "/dst/a"]])
      .build(captureArtifactContext(artifacts));

    const script = artifacts.at(-1)?.steps[0]?.script;
    if (typeof script !== "string") {
      throw new Error("UserEnvironment did not produce a step script");
    }

    const mkdirLine = 'mkdir -p "$(dirname /dst/a)"';
    const linkLine = "ln -s /src/a /dst/a";
    expect(script).toContain(mkdirLine);
    expect(script.indexOf(mkdirLine)).toBeLessThan(script.indexOf(linkLine));
  });
});
