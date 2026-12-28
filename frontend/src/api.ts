export interface Salle {
  id: number;
  nom: string;
  capacite: number;
}

export interface Demande {
  date: string;
  heure_debut: string;
  heure_fin: string;
  participants: number;
}

export interface Reservation extends Demande {
  numero: number;
  salle_id: number;
}

/** Décision du système : le message est le motif qu'il a fourni. */
export class Refus extends Error {}

async function appeler<T>(url: string, options?: RequestInit): Promise<T> {
  let reponse: Response;
  let corps;
  try {
    reponse = await fetch(`/api${url}`, options);
    corps = reponse.status === 204 ? undefined : await reponse.json();
  } catch {
    // Panne réseau, ou réponse d'un intermédiaire (serveur Vite) à la place de l'API.
    throw new Error(
      "Le système de réservation est injoignable. Réessayez dans quelques instants.",
    );
  }
  if (!reponse.ok) throw new Refus(corps.erreur);
  return corps;
}

export const listerSalles = () => appeler<Salle[]>("/salles");

export const consulter = (salleId: string, date: string) =>
  appeler<Reservation[]>(`/salles/${salleId}/reservations?date=${date}`);

export const reserver = (salleId: string, demande: Demande) =>
  appeler<Reservation>(`/salles/${salleId}/reservations`, {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify(demande),
  });

export const annuler = (numero: number) =>
  appeler<void>(`/reservations/${numero}`, { method: "DELETE" });
