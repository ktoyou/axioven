const vscode = require("vscode");
const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");

async function until(test, label) {
  const deadline = Date.now() + 15000;
  while (Date.now() < deadline) {
    const result = await test();
    if (result) return result;
    await new Promise((resolve) => setTimeout(resolve, 100));
  }
  throw new Error("Timed out waiting for " + label);
}

exports.run = async function () {
  const folder = vscode.workspace.workspaceFolders[0];
  const project = folder.uri.fsPath;
  const file = (relative) => vscode.Uri.file(path.join(project, relative));
  const evidence = {
    passed: false,
    version: vscode.version,
    trusted: vscode.workspace.isTrusted,
  };
  const record = () =>
    fs.writeFileSync(
      path.join(project, "integration.json"),
      JSON.stringify(evidence),
    );
  record();
  try {
    assert.ok(evidence.trusted);
    const spec = await vscode.workspace.openTextDocument(
      file("specs/account.spec.axv"),
    );
    await vscode.window.showTextDocument(spec);
    assert.equal(spec.languageId, "axioven");
    const extension = vscode.extensions.getExtension("ktoyou.axioven");
    await until(() => extension?.isActive, "automatic language activation");
    const symbols = await until(async () => {
      const items = await vscode.commands.executeCommand(
        "vscode.executeDocumentSymbolProvider",
        spec.uri,
      );
      return items?.length && items;
    }, "contract declarations");
    assert.equal(symbols[0].name, "withdraw");
    evidence.symbol = symbols[0].name;
    record();

    const main = await vscode.workspace.openTextDocument(file("src/main.axv"));
    const editor = await vscode.window.showTextDocument(main);
    assert.equal(main.languageId, "axioven");
    const original = main.getText();
    const replace = async (text) => {
      const range = new vscode.Range(
        main.positionAt(0),
        main.positionAt(main.getText().length),
      );
      assert.ok(await editor.edit((edit) => edit.replace(range, text)));
    };
    await replace('fn main()->Unit effects[Console.Write]{print("🙂");@}');
    const diagnostic = await until(
      () =>
        vscode.languages
          .getDiagnostics(main.uri)
          .find((d) => d.code === "E1001"),
      "live error",
    );
    assert.equal(diagnostic.range.start.character, main.getText().indexOf("@"));
    evidence.error = diagnostic.code;
    await replace("fn main()->Unit effects[Console.Write]{print(42);}");
    await until(
      () => !vscode.languages.getDiagnostics(main.uri).length,
      "diagnostic clearing",
    );
    const edits = await vscode.commands.executeCommand(
      "vscode.executeFormatDocumentProvider",
      main.uri,
      { insertSpaces: true, tabSize: 4 },
    );
    // VS Code can minimize a full replacement into several whitespace edits.
    const changes = new vscode.WorkspaceEdit();
    changes.set(main.uri, edits);
    assert.ok(await vscode.workspace.applyEdit(changes));
    assert.equal(
      main.getText(),
      "fn main() -> Unit effects [Console.Write] {\n    print(42);\n}\n",
    );
    assert.equal(fs.readFileSync(main.uri.fsPath, "utf8"), original);
    await replace(original);
    await main.save();
    evidence.formatting = true;
    record();

    const breakpoint = new vscode.SourceBreakpoint(
      new vscode.Location(spec.uri, new vscode.Position(5, 0)),
    );
    vscode.debug.addBreakpoints([breakpoint]);
    let paused = null,
      done = false,
      output = "";
    const tracker = vscode.debug.registerDebugAdapterTrackerFactory("axioven", {
      createDebugAdapterTracker(session) {
        return {
          onDidSendMessage(m) {
            if (m.event === "stopped") paused = session;
            if (m.event === "output" && m.body.category === "stdout")
              output += m.body.output;
            if (m.event === "terminated") done = true;
          },
        };
      },
    });
    try {
      assert.ok(
        await vscode.debug.startDebugging(folder, {
          type: "axioven",
          request: "launch",
          project,
          name: "Bank test",
          stopOnEntry: false,
        }),
      );
      const session = await until(() => paused, "contract breakpoint");
      const frames = await session.customRequest("stackTrace", { threadId: 1 });
      assert.equal(frames.stackFrames[0].line, 6);
      assert.equal(frames.stackFrames[0].name, "withdraw");
      const scope = await session.customRequest("scopes", {
        frameId: frames.stackFrames[0].id,
      });
      const locals = await session.customRequest("variables", {
        variablesReference: scope.scopes[0].variablesReference,
      });
      assert.equal(
        locals.variables.find((v) => v.name === "result").value,
        "80",
      );
      evidence.breakpoint = frames.stackFrames[0].line;
      await session.customRequest("continue", { threadId: 1 });
      await until(() => done, "successful termination");
      assert.equal(output, "80\n");
      evidence.output = output.trim();
    } finally {
      tracker.dispose();
      vscode.debug.removeBreakpoints([breakpoint]);
    }
    evidence.passed = true;
  } catch (e) {
    evidence.failure = String(e.stack ?? e);
    throw e;
  } finally {
    record();
  }
};
