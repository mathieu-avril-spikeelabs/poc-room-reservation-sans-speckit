import { useEffect, useState, type SubmitEvent } from "react";
import {
  annuler,
  consulter,
  listerSalles,
  Refus,
  reserver,
  type Reservation,
  type Salle,
} from "./api";

const SAISIE_VIDE = { debut: "", fin: "", participants: "" };

/** Date locale du jour, au format AAAA-MM-JJ. */
function aujourdhui() {
  const jour = new Date();
  const deuxChiffres = (n: number) => String(n).padStart(2, "0");
  return `${jour.getFullYear()}-${deuxChiffres(jour.getMonth() + 1)}-${deuxChiffres(jour.getDate())}`;
}

const enFrancais = (date: string) => date.split("-").reverse().join("/");

export function App() {
  const [salles, setSalles] = useState<Salle[]>();
  const [erreurSalles, setErreurSalles] = useState("");
  const [salleId, setSalleId] = useState("");
  const [date, setDate] = useState(aujourdhui);
  // `cle` désigne la salle et la date chargées, pour ne jamais montrer une autre journée.
  const [journee, setJournee] = useState<{
    cle: string;
    reservations?: Reservation[];
    erreur?: string;
  }>();
  const [saisie, setSaisie] = useState(SAISIE_VIDE);
  const [message, setMessage] = useState<{ refus: boolean; texte: string }>();
  const [enCours, setEnCours] = useState(false);
  // Chaque incrément relance les chargements.
  const [version, setVersion] = useState(0);
  const recharger = () => setVersion((v) => v + 1);

  const cle = `${salleId} ${date}`;
  const vue = journee?.cle === cle ? journee : undefined;

  useEffect(() => {
    if (salles) return;
    listerSalles().then(
      (liste) => {
        setSalles(liste);
        setErreurSalles("");
      },
      (erreur: Error) => setErreurSalles(erreur.message),
    );
  }, [salles, version]);

  useEffect(() => {
    if (!salleId || !date) return;
    let perimee = false;
    consulter(salleId, date).then(
      (reservations) => perimee || setJournee({ cle, reservations }),
      (erreur: Error) => perimee || setJournee({ cle, erreur: erreur.message }),
    );
    return () => {
      perimee = true;
    };
  }, [salleId, date, cle, version]);

  /** Exécute une action qui renvoie son message de confirmation, puis actualise la vue. */
  async function executer(action: () => Promise<string>) {
    setEnCours(true);
    setMessage(undefined);
    try {
      setMessage({ refus: false, texte: await action() });
      recharger();
    } catch (erreur) {
      setMessage({ refus: true, texte: (erreur as Error).message });
      // Un refus peut révéler une vue dépassée (créneau pris ou annulé entre-temps).
      if (erreur instanceof Refus) recharger();
    } finally {
      setEnCours(false);
    }
  }

  function soumettre(evenement: SubmitEvent) {
    evenement.preventDefault();
    void executer(async () => {
      const acceptee = await reserver(salleId, {
        date,
        heure_debut: saisie.debut,
        heure_fin: saisie.fin,
        participants: Number(saisie.participants),
      });
      setSaisie(SAISIE_VIDE);
      return `Réservation n° ${acceptee.numero} confirmée, le ${enFrancais(acceptee.date)} de ${acceptee.heure_debut} à ${acceptee.heure_fin}.`;
    });
  }

  function demanderAnnulation({ numero, heure_debut, heure_fin }: Reservation) {
    const question = `Annuler la réservation n° ${numero}, le ${enFrancais(date)} de ${heure_debut} à ${heure_fin} ?`;
    if (!window.confirm(question)) return;
    void executer(async () => {
      await annuler(numero);
      return `Réservation n° ${numero} annulée.`;
    });
  }

  const erreurChargement = erreurSalles || vue?.erreur;

  return (
    <main>
      <h1>Réservation de salles</h1>

      <div className="champs">
        <label>
          Salle
          <select
            value={salleId}
            onChange={(e) => {
              setSalleId(e.target.value);
              setMessage(undefined);
            }}
          >
            <option value="" disabled>
              Choisir une salle
            </option>
            {salles?.map(({ id, nom, capacite }) => (
              <option key={id} value={id}>
                {`${nom} (${capacite} places)`}
              </option>
            ))}
          </select>
        </label>
        <label>
          Date
          <input
            type="date"
            value={date}
            onChange={(e) => {
              setDate(e.target.value);
              setMessage(undefined);
            }}
          />
        </label>
      </div>

      {message && (
        <p
          role={message.refus ? "alert" : "status"}
          className={message.refus ? "refus" : "confirmation"}
        >
          {message.texte}
        </p>
      )}

      {erreurChargement && (
        <div className="refus">
          <p role="alert">{erreurChargement}</p>
          <button type="button" onClick={recharger}>
            Réessayer
          </button>
        </div>
      )}

      {salleId && date ? (
        <>
          <section>
            <h2>Réservations du {enFrancais(date)}</h2>
            {!vue && <p>Chargement…</p>}
            {vue?.reservations?.length === 0 && (
              <p>Aucune réservation pour cette journée.</p>
            )}
            {!!vue?.reservations?.length && (
              <table>
                <thead>
                  <tr>
                    <th>Horaires</th>
                    <th>Participants</th>
                    <th>N° de réservation</th>
                    <th>Action</th>
                  </tr>
                </thead>
                <tbody>
                  {vue.reservations.map((reservation) => (
                    <tr key={reservation.numero}>
                      <td>
                        {`${reservation.heure_debut} – ${reservation.heure_fin}`}
                      </td>
                      <td>{reservation.participants}</td>
                      <td>{reservation.numero}</td>
                      <td>
                        <button
                          type="button"
                          disabled={enCours}
                          aria-label={`Annuler la réservation n° ${reservation.numero}`}
                          onClick={() => demanderAnnulation(reservation)}
                        >
                          Annuler
                        </button>
                      </td>
                    </tr>
                  ))}
                </tbody>
              </table>
            )}
          </section>

          <section>
            <h2>Réserver un créneau</h2>
            {/* Le navigateur vérifie seulement que la saisie est complète et bien
                formée ; les règles métier sont jugées par le système. */}
            <form className="champs" onSubmit={soumettre}>
              <label>
                Heure de début
                <input
                  type="time"
                  required
                  value={saisie.debut}
                  onChange={(e) =>
                    setSaisie({ ...saisie, debut: e.target.value })
                  }
                />
              </label>
              <label>
                Heure de fin
                <input
                  type="time"
                  required
                  value={saisie.fin}
                  onChange={(e) =>
                    setSaisie({ ...saisie, fin: e.target.value })
                  }
                />
              </label>
              <label>
                Participants
                <input
                  type="number"
                  required
                  min={0}
                  value={saisie.participants}
                  onChange={(e) =>
                    setSaisie({ ...saisie, participants: e.target.value })
                  }
                />
              </label>
              <button disabled={enCours}>Réserver</button>
            </form>
          </section>
        </>
      ) : (
        <p>Choisissez une salle et une date pour voir les réservations.</p>
      )}
    </main>
  );
}
