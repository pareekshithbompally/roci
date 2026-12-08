import Client
import UI

extension ModelBadge {
    /// The badge for a model Rust credits: its maker's or provider's tile (`BrandLogo`), its readable name, and its
    /// provider's name on hover.
    public init(_ credit: ModelCredit) {
        let logo =
            credit.logo == nil && credit.maker == nil
            ? BrandLogo.provider(credit.provider) : BrandLogo.model(logo: credit.logo, maker: credit.maker)
        self.init(logo: logo, title: credit.label, provider: credit.providerTitle)
    }
}
