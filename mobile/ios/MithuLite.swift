import UIKit
import WebKit

@main
final class AppDelegate: UIResponder, UIApplicationDelegate {
    var window: UIWindow?

    func application(
        _ application: UIApplication,
        didFinishLaunchingWithOptions launchOptions: [UIApplication.LaunchOptionsKey: Any]?
    ) -> Bool {
        let window = UIWindow(frame: UIScreen.main.bounds)
        window.rootViewController = ViewController()
        window.makeKeyAndVisible()
        self.window = window
        return true
    }
}

/// Mithu Lite on iOS: a system web view under a phone toolbar in the
/// shape of the shared mobile frame (`mithu_ui::mobile`): a top bar
/// with the address field, a tab-count button, and an overflow menu.
/// The bundle id is org.mithu.lite. Internal pages are the shared
/// generated documents in the app bundle (newtab, history, downloads,
/// bookmarks, settings), written by the mithu-mobile crate at build
/// time. This target is built unsigned on the macOS CI runner; it is
/// not compiled in the Rust tree.
final class ViewController: UIViewController, WKNavigationDelegate, UITextFieldDelegate {
    private let address = UITextField()
    private let tabsButton = UIButton(type: .system)
    private let progress = UIProgressView(progressViewStyle: .bar)
    private var webs: [WKWebView] = []
    private var current = -1
    private var observation: NSKeyValueObservation?

    override func viewDidLoad() {
        super.viewDidLoad()
        view.backgroundColor = .systemBackground

        let bar = UIStackView()
        bar.axis = .horizontal
        bar.spacing = 4
        bar.alignment = .center
        bar.isLayoutMarginsRelativeArrangement = true
        bar.layoutMargins = UIEdgeInsets(top: 4, left: 8, bottom: 4, right: 0)

        address.placeholder = "Search or type a web address"
        address.borderStyle = .roundedRect
        address.returnKeyType = .go
        address.autocapitalizationType = .none
        address.autocorrectionType = .no
        address.delegate = self
        address.heightAnchor.constraint(equalToConstant: 48).isActive = true
        bar.addArrangedSubview(address)

        tabsButton.titleLabel?.font = .systemFont(ofSize: 17, weight: .medium)
        tabsButton.addTarget(self, action: #selector(showTabs), for: .touchUpInside)
        tabsButton.widthAnchor.constraint(equalToConstant: 48).isActive = true
        tabsButton.heightAnchor.constraint(equalToConstant: 48).isActive = true
        bar.addArrangedSubview(tabsButton)

        let menuButton = UIButton(type: .system)
        menuButton.setTitle("⋮", for: .normal)
        menuButton.titleLabel?.font = .systemFont(ofSize: 22)
        menuButton.addTarget(self, action: #selector(showMenu), for: .touchUpInside)
        menuButton.widthAnchor.constraint(equalToConstant: 48).isActive = true
        menuButton.heightAnchor.constraint(equalToConstant: 48).isActive = true
        bar.addArrangedSubview(menuButton)

        let stack = UIStackView(arrangedSubviews: [bar, progress])
        stack.axis = .vertical
        stack.translatesAutoresizingMaskIntoConstraints = false
        view.addSubview(stack)
        NSLayoutConstraint.activate([
            stack.topAnchor.constraint(equalTo: view.safeAreaLayoutGuide.topAnchor),
            stack.leadingAnchor.constraint(equalTo: view.leadingAnchor),
            stack.trailingAnchor.constraint(equalTo: view.trailingAnchor),
        ])
        progress.isHidden = true

        openTab(bundlePage("newtab"))
    }

    private func bundlePage(_ name: String) -> URL? {
        Bundle.main.url(forResource: name, withExtension: "html")
    }

    private func makeWebView() -> WKWebView {
        let web = WKWebView(frame: .zero)
        web.navigationDelegate = self
        web.translatesAutoresizingMaskIntoConstraints = false
        view.addSubview(web)
        NSLayoutConstraint.activate([
            web.topAnchor.constraint(equalTo: progress.bottomAnchor),
            web.leadingAnchor.constraint(equalTo: view.leadingAnchor),
            web.trailingAnchor.constraint(equalTo: view.trailingAnchor),
            web.bottomAnchor.constraint(equalTo: view.bottomAnchor),
        ])
        return web
    }

    private func openTab(_ url: URL?) {
        let web = makeWebView()
        webs.append(web)
        selectTab(webs.count - 1)
        if let url = url {
            if url.isFileURL {
                web.loadFileURL(url, allowingReadAccessTo: url.deletingLastPathComponent())
            } else {
                web.load(URLRequest(url: url))
            }
        }
    }

    private func selectTab(_ index: Int) {
        guard webs.indices.contains(index) else { return }
        current = index
        for (i, web) in webs.enumerated() {
            web.isHidden = i != index
        }
        let web = webs[index]
        address.text = displayUrl(web.url)
        tabsButton.setTitle("\(webs.count)", for: .normal)
        observation = web.observe(\.estimatedProgress) { [weak self] web, _ in
            self?.progress.progress = Float(web.estimatedProgress)
            self?.progress.isHidden = !(web.estimatedProgress > 0.0 && web.estimatedProgress < 1.0)
        }
    }

    private func closeTab(_ index: Int) {
        guard webs.indices.contains(index) else { return }
        webs[index].removeFromSuperview()
        webs.remove(at: index)
        if webs.isEmpty() {
            openTab(bundlePage("newtab"))
        } else {
            selectTab(min(index, webs.count - 1))
        }
    }

    private func displayUrl(_ url: URL?) -> String {
        guard var text = url?.absoluteString else { return "" }
        if text.hasPrefix("file://") { return "" }
        for prefix in ["https://", "http://"] where text.hasPrefix(prefix) {
            text = String(text.dropFirst(prefix.count))
        }
        if text.hasSuffix("/") { text = String(text.dropLast()) }
        return text
    }

    /// Bare hosts become HTTPS; anything else is a DuckDuckGo search,
    /// the same rule as `mithu_ui::parse_location`.
    private func parseLocation(_ input: String) -> URL? {
        let text = input.trimmingCharacters(in: .whitespaces)
        if text.isEmpty { return bundlePage("newtab") }
        if text.contains("://") { return URL(string: text) }
        if !text.contains(" ") && text.contains(".") { return URL(string: "https://" + text) }
        let query = text.addingPercentEncoding(withAllowedCharacters: .urlQueryAllowed) ?? text
        return URL(string: "https://duckduckgo.com/?q=" + query)
    }

    private func loadPage(_ name: String) {
        guard let url = bundlePage(name) else { return }
        webs[current].loadFileURL(url, allowingReadAccessTo: url.deletingLastPathComponent())
    }

    @objc private func showTabs() {
        let sheet = UIAlertController(title: "Tabs", message: nil, preferredStyle: .actionSheet)
        for (i, web) in webs.enumerated() {
            let title = (web.title?.isEmpty == false ? web.title! : web.url?.absoluteString) ?? "New Tab"
            sheet.addAction(UIAlertAction(title: (i == current ? "● " : "") + title, style: .default) { _ in
                self.selectTab(i)
            })
        }
        sheet.addAction(UIAlertAction(title: "New tab", style: .default) { _ in
            self.openTab(self.bundlePage("newtab"))
        })
        sheet.addAction(UIAlertAction(title: "Close tab", style: .destructive) { _ in
            self.closeTab(self.current)
        })
        sheet.addAction(UIAlertAction(title: "Cancel", style: .cancel))
        present(sheet, animated: true)
    }

    @objc private func showMenu() {
        // The Lite overflow sheet, mirroring mithu_ui::mobile::menu_items(true).
        let sheet = UIAlertController(title: nil, message: nil, preferredStyle: .actionSheet)
        sheet.addAction(UIAlertAction(title: "New tab", style: .default) { _ in
            self.openTab(self.bundlePage("newtab"))
        })
        sheet.addAction(UIAlertAction(title: "History", style: .default) { _ in self.loadPage("history") })
        sheet.addAction(UIAlertAction(title: "Downloads", style: .default) { _ in self.loadPage("downloads") })
        sheet.addAction(UIAlertAction(title: "Bookmarks", style: .default) { _ in self.loadPage("bookmarks") })
        sheet.addAction(UIAlertAction(title: "Share", style: .default) { _ in self.share() })
        sheet.addAction(UIAlertAction(title: "Settings", style: .default) { _ in self.loadPage("settings") })
        sheet.addAction(UIAlertAction(title: "Cancel", style: .cancel))
        present(sheet, animated: true)
    }

    private func share() {
        guard let url = webs[current].url else { return }
        let activity = UIActivityViewController(activityItems: [url], applicationActivities: nil)
        present(activity, animated: true)
    }

    func textFieldShouldReturn(_ textField: UITextField) -> Bool {
        if let url = parseLocation(textField.text ?? "") {
            webs[current].load(URLRequest(url: url))
        }
        textField.resignFirstResponder()
        return true
    }

    func webView(_ webView: WKWebView, didFinish navigation: WKNavigation!) {
        if webView === webs[current] {
            address.text = displayUrl(webView.url)
            tabsButton.setTitle("\(webs.count)", for: .normal)
        }
    }
}
