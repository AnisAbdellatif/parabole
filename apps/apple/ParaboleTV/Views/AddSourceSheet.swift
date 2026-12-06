import ParaboleKit
import SwiftUI

struct AddSourceSheet: View {
    @Bindable var sourcesStore: SourcesStore
    @Binding var isPresented: Bool

    @State private var pasteText = ""
    @State private var nameText = ""
    @State private var preview: PastePreview?

    var body: some View {
        VStack(alignment: .leading, spacing: Theme.sectionSpacing) {
            Text("Add Playlist Source")
                .font(Theme.titleFont)

            VStack(alignment: .leading, spacing: 14) {
                Text("Paste M3U URL or Xtream link")
                    .font(Theme.bodyFont)
                TextField("https://... or http://host/get.php?...", text: $pasteText)
                    .font(Theme.bodyFont)
                    .textInputAutocapitalization(.never)
                    .autocorrectionDisabled()
                    .onChange(of: pasteText) { _, newValue in
                        Task { preview = await sourcesStore.inspectPaste(newValue) }
                    }

                if let preview, !pasteText.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty {
                    Text(preview.status)
                        .font(Theme.secondaryFont)
                        .foregroundStyle(preview.kind == nil ? .orange : .green)
                }
            }

            VStack(alignment: .leading, spacing: 14) {
                Text("Name (optional)")
                    .font(Theme.bodyFont)
                TextField(preview?.suggestedName ?? "Playlist", text: $nameText)
                    .font(Theme.bodyFont)
            }

            if let error = sourcesStore.errorText {
                Text(error)
                    .font(Theme.secondaryFont)
                    .foregroundStyle(.red)
            }

            HStack(spacing: Theme.itemSpacing) {
                Button("Cancel", role: .cancel) {
                    pasteText = ""
                    isPresented = false
                }
                .font(Theme.bodyFont)

                Button {
                    let input = pasteText
                    let name = nameText
                    pasteText = ""
                    Task {
                        if await sourcesStore.addFromPaste(text: input, name: name) {
                            isPresented = false
                        }
                    }
                } label: {
                    if sourcesStore.isAdding {
                        ProgressView()
                    } else {
                        Text("Add Source")
                            .font(Theme.bodyFont)
                    }
                }
                .disabled(
                    sourcesStore.isAdding
                    || pasteText.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty
                )
            }
        }
        .padding(.horizontal, Theme.horizontalMargin)
        .padding(.vertical, Theme.verticalMargin)
    }
}
