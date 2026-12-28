import {
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
  within,
} from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { App } from "./App";

type Reponse = Response | Promise<Response>;

const INJOIGNABLE = /système de réservation est injoignable/;
const JOURNEE = "GET /api/salles/1/reservations?date=2030-01-15";
const RESERVER = "POST /api/salles/1/reservations";

/** Réponses du faux système, par « MÉTHODE url ». */
let reponses: Record<string, () => Reponse>;
let appels: { cle: string; corps: unknown }[];

const json = (statut: number, corps: unknown) =>
  new Response(JSON.stringify(corps), { status: statut });

const reservation = (numero: number, debut: string, fin: string) => ({
  numero,
  salle_id: 1,
  date: "2030-01-15",
  heure_debut: debut,
  heure_fin: fin,
  participants: 3,
});

beforeEach(() => {
  // 00:30 à Paris : en UTC, on est encore la veille.
  vi.useFakeTimers({ toFake: ["Date"], now: new Date("2030-01-14T23:30:00Z") });
  appels = [];
  reponses = {
    "GET /api/salles": () =>
      json(200, [
        { id: 1, nom: "Ampère", capacite: 4 },
        { id: 2, nom: "Curie", capacite: 8 },
      ]),
    [JOURNEE]: () => json(200, []),
  };
  vi.stubGlobal("fetch", async (url: string, options?: RequestInit) => {
    const cle = `${options?.method ?? "GET"} ${url}`;
    appels.push({
      cle,
      corps: options?.body && JSON.parse(options.body as string),
    });
    if (!reponses[cle]) throw new Error(`Requête inattendue : ${cle}`);
    return reponses[cle]();
  });
});

afterEach(() => {
  cleanup();
  vi.useRealTimers();
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
});

const champ = (nom: string) => screen.getByLabelText<HTMLInputElement>(nom);

async function choisirAmpere() {
  render(<App />);
  await screen.findByRole("option", { name: "Ampère (4 places)" });
  await userEvent.selectOptions(champ("Salle"), "Ampère (4 places)");
}

async function saisirEtReserver() {
  await userEvent.type(champ("Heure de début"), "09:00");
  await userEvent.type(champ("Heure de fin"), "10:30");
  await userEvent.type(champ("Participants"), "3");
  await userEvent.click(screen.getByRole("button", { name: "Réserver" }));
}

const lignes = () =>
  screen
    .getAllByRole("row")
    .slice(1)
    .map((ligne) =>
      within(ligne)
        .getAllByRole("cell")
        .slice(0, 3)
        .map((cellule) => cellule.textContent),
    );

test("propose les salles avec leur capacité et la date du jour", async () => {
  render(<App />);
  expect(
    await screen.findByRole("option", { name: "Curie (8 places)" }),
  ).toBeTruthy();
  expect(champ("Date").value).toBe("2030-01-15");
});

test("affiche les réservations de la journée dans l'ordre du système", async () => {
  reponses[JOURNEE] = () =>
    json(200, [
      reservation(7, "09:00", "10:00"),
      reservation(2, "14:00", "15:30"),
    ]);
  await choisirAmpere();
  await screen.findByRole("table");
  expect(lignes()).toEqual([
    ["09:00 – 10:00", "3", "7"],
    ["14:00 – 15:30", "3", "2"],
  ]);
});

test("indique clairement une journée sans réservation", async () => {
  await choisirAmpere();
  expect(
    await screen.findByText("Aucune réservation pour cette journée."),
  ).toBeTruthy();
});

test("recharge la vue au changement de date", async () => {
  reponses["GET /api/salles/1/reservations?date=2030-01-16"] = () =>
    json(200, [reservation(5, "11:00", "12:00")]);
  await choisirAmpere();
  await screen.findByText("Aucune réservation pour cette journée.");
  fireEvent.change(champ("Date"), { target: { value: "2030-01-16" } });
  expect(await screen.findByText("11:00 – 12:00")).toBeTruthy();
});

test("ignore la réponse tardive d'une salle qui n'est plus choisie", async () => {
  let repondreAmpere!: (reponse: Response) => void;
  reponses[JOURNEE] = () =>
    new Promise((resoudre) => (repondreAmpere = resoudre));
  reponses["GET /api/salles/2/reservations?date=2030-01-15"] = () =>
    json(200, [reservation(8, "16:00", "17:00")]);
  await choisirAmpere();
  await userEvent.selectOptions(champ("Salle"), "Curie (8 places)");
  await screen.findByText("16:00 – 17:00");
  repondreAmpere(json(200, [reservation(9, "08:00", "08:30")]));
  await new Promise((suite) => setTimeout(suite, 20));
  expect(lignes()).toEqual([["16:00 – 17:00", "3", "8"]]);
});

test("réserve un créneau, met la vue à jour et rappelle le numéro", async () => {
  await choisirAmpere();
  await screen.findByText("Aucune réservation pour cette journée.");
  reponses[RESERVER] = () => json(201, reservation(12, "09:00", "10:30"));
  reponses[JOURNEE] = () => json(200, [reservation(12, "09:00", "10:30")]);
  await saisirEtReserver();

  const message = await screen.findByRole("status");
  expect(message.textContent).toContain("Réservation n° 12 confirmée");
  await screen.findByRole("table");
  expect(lignes()).toEqual([["09:00 – 10:30", "3", "12"]]);
  expect(appels.find(({ cle }) => cle === RESERVER)?.corps).toEqual({
    date: "2030-01-15",
    heure_debut: "09:00",
    heure_fin: "10:30",
    participants: 3,
  });
});

test("affiche le motif d'un refus, garde la saisie et actualise la vue", async () => {
  await choisirAmpere();
  await screen.findByText("Aucune réservation pour cette journée.");
  const motif = "La salle « Ampère » est déjà réservée de 09:00 à 10:00.";
  reponses[RESERVER] = () => json(409, { erreur: motif });
  reponses[JOURNEE] = () => json(200, [reservation(3, "09:00", "10:00")]);
  await saisirEtReserver();

  expect((await screen.findByRole("alert")).textContent).toBe(motif);
  expect(champ("Heure de début").value).toBe("09:00");
  expect(champ("Heure de fin").value).toBe("10:30");
  expect(champ("Participants").value).toBe("3");
  expect(await screen.findByText("09:00 – 10:00")).toBeTruthy();
});

test("laisse le système juger un horaire non aligné", async () => {
  await choisirAmpere();
  reponses[RESERVER] = () => json(422, { erreur: "Créneau non aligné." });
  await userEvent.type(champ("Heure de début"), "09:10");
  await userEvent.type(champ("Heure de fin"), "08:00");
  await userEvent.type(champ("Participants"), "500");
  await userEvent.click(screen.getByRole("button", { name: "Réserver" }));
  expect((await screen.findByRole("alert")).textContent).toBe(
    "Créneau non aligné.",
  );
});

test("n'envoie pas deux fois la même demande", async () => {
  await choisirAmpere();
  let repondre!: (reponse: Response) => void;
  reponses[RESERVER] = () => new Promise((resoudre) => (repondre = resoudre));
  await saisirEtReserver();
  await userEvent.click(screen.getByRole("button", { name: "Réserver" }));
  repondre(json(201, reservation(12, "09:00", "10:30")));
  await screen.findByRole("status");
  expect(appels.filter(({ cle }) => cle === RESERVER)).toHaveLength(1);
});

test("annule une réservation après confirmation", async () => {
  reponses[JOURNEE] = () => json(200, [reservation(7, "09:00", "10:00")]);
  const confirmer = vi.spyOn(window, "confirm").mockReturnValue(true);
  await choisirAmpere();
  const bouton = await screen.findByRole("button", {
    name: "Annuler la réservation n° 7",
  });
  reponses["DELETE /api/reservations/7"] = () =>
    new Response(null, { status: 204 });
  reponses[JOURNEE] = () => json(200, []);
  await userEvent.click(bouton);

  expect(confirmer).toHaveBeenCalledOnce();
  expect((await screen.findByRole("status")).textContent).toBe(
    "Réservation n° 7 annulée.",
  );
  expect(
    await screen.findByText("Aucune réservation pour cette journée."),
  ).toBeTruthy();
});

test("n'annule rien sans confirmation", async () => {
  reponses[JOURNEE] = () => json(200, [reservation(7, "09:00", "10:00")]);
  vi.spyOn(window, "confirm").mockReturnValue(false);
  await choisirAmpere();
  await userEvent.click(
    await screen.findByRole("button", { name: "Annuler la réservation n° 7" }),
  );
  expect(appels.some(({ cle }) => cle.startsWith("DELETE"))).toBe(false);
  expect(lignes()).toHaveLength(1);
});

test("affiche le motif d'un refus d'annulation", async () => {
  reponses[JOURNEE] = () => json(200, [reservation(7, "09:00", "10:00")]);
  vi.spyOn(window, "confirm").mockReturnValue(true);
  const motif = "La réservation n° 7 est déjà terminée.";
  reponses["DELETE /api/reservations/7"] = () => json(409, { erreur: motif });
  await choisirAmpere();
  await userEvent.click(
    await screen.findByRole("button", { name: "Annuler la réservation n° 7" }),
  );
  expect((await screen.findByRole("alert")).textContent).toBe(motif);
  expect(lignes()).toHaveLength(1);
});

test("signale un système injoignable au démarrage et permet de réessayer", async () => {
  const salles = reponses["GET /api/salles"];
  // Réponse du serveur Vite quand l'API est arrêtée.
  reponses["GET /api/salles"] = () => new Response("", { status: 500 });
  render(<App />);
  expect((await screen.findByRole("alert")).textContent).toMatch(INJOIGNABLE);
  reponses["GET /api/salles"] = salles;
  await userEvent.click(screen.getByRole("button", { name: "Réessayer" }));
  await screen.findByRole("option", { name: "Ampère (4 places)" });
  await waitFor(() => expect(screen.queryByRole("alert")).toBeNull());
});

test("signale un système injoignable pendant une réservation sans perdre la saisie", async () => {
  await choisirAmpere();
  await screen.findByText("Aucune réservation pour cette journée.");
  reponses[RESERVER] = () => Promise.reject(new TypeError("Failed to fetch"));
  await saisirEtReserver();
  expect((await screen.findByRole("alert")).textContent).toMatch(INJOIGNABLE);
  expect(champ("Heure de début").value).toBe("09:00");
  expect(champ("Participants").value).toBe("3");
});
