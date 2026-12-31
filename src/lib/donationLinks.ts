/** Enlaces oficiales del creador y de donación de MoHov. */
export const CREATOR = {
  name: "Hovilden",
  socialUrl: "https://linktr.ee/hovil",
  socialLabel: "linktr.ee/hovil",
  githubUrl: "https://github.com/Hovilden",
};

export type DonationLink = {
  id: "kofi" | "paypal";
  label: string;
  url: string;
  title: string;
  subtitle: string;
};

export const DONATION_LINKS: DonationLink[] = [
  {
    id: "kofi",
    label: "Ko-fi",
    url: "https://ko-fi.com/hovilden",
    title: "Apoyar en Ko-fi",
    subtitle: "Invítame un café",
  },
  {
    id: "paypal",
    label: "PayPal",
    url: "https://www.paypal.com/paypalme/hovilden",
    title: "Donar con PayPal",
    subtitle: "Enviar una donación",
  },
];
